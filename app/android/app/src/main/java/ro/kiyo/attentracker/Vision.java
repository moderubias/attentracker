package ro.kiyo.attentracker;

import android.content.res.AssetManager;
import androidx.camera.core.ImageProxy;
import ai.onnxruntime.*;
import java.io.*;
import java.nio.*;
import java.util.*;

/** One analyzer thread owns both sessions. Images never leave the process. */
final class Vision implements AutoCloseable {
    private static final int S = 320, PLANE = S*S;
    private static final long[] SHAPE = {1,3,S,S};
    private final OrtEnvironment env = OrtEnvironment.getEnvironment();
    private OrtSession face, phone;
    private final float[] pixels = new float[3*PLANE];

    Vision(AssetManager assets, boolean detectPhone) throws Exception {
        try (OrtSession.SessionOptions options = new OrtSession.SessionOptions()) {
            options.setIntraOpNumThreads(2);
            face = env.createSession(read(assets,"yunet-dynamic.onnx"),options);
            if (detectPhone) phone = env.createSession(read(assets,"nanodet-plus-m_320.onnx"),options);
        } catch(Exception failure) { close(); throw failure; }
    }

    private static byte[] read(AssetManager assets, String name) throws IOException {
        try (InputStream in = assets.open(name); ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buf = new byte[16384];
            for(int n;(n=in.read(buf))!=-1;) out.write(buf,0,n);
            return out.toByteArray();
        }
    }

    static final class Result {
        int count;
        float score, nearby=-1;
        boolean frontal;
    }
    private static final class Box {
        float x,y,w,h,score;
        boolean frontal;
        float overlap(Box b) {
            float dx=Math.min(x+w,b.x+b.w)-Math.max(x,b.x);
            float dy=Math.min(y+h,b.y+b.h)-Math.max(y,b.y);
            float intersection=Math.max(0,dx)*Math.max(0,dy);
            return intersection/(w*h+b.w*b.h-intersection);
        }
    }

    private static int sample(ImageProxy.PlaneProxy plane,int x,int y) {
        return plane.getBuffer().get(y*plane.getRowStride()+x*plane.getPixelStride())&255;
    }
    private static float clamp(float x){return Math.max(0,Math.min(x,255));}

    private void prepare(ImageProxy image) {
        Arrays.fill(pixels,0);
        int width=image.getWidth(),height=image.getHeight();
        int rotation=image.getImageInfo().getRotationDegrees();
        boolean rotated=rotation==90||rotation==270;
        int rw=rotated?height:width,rh=rotated?width:height;
        float scale=(float)S/Math.max(rw,rh);
        int dw=Math.round(rw*scale),dh=Math.round(rh*scale);
        ImageProxy.PlaneProxy[] planes=image.getPlanes();
        for(int j=0;j<dh;j++) for(int i=0;i<dw;i++) {
            int u=i*rw/dw,v=j*rh/dh;
            int x=switch(rotation){case 90->v;case 180->width-1-u;case 270->width-1-v;default->u;};
            int y=switch(rotation){case 90->height-1-u;case 180->height-1-v;case 270->u;default->v;};
            int k=(j+(S-dh)/2)*S+i+(S-dw)/2;
            float l=1.164f*(sample(planes[0],x,y)-16);
            float cb=sample(planes[1],x/2,y/2)-128,cr=sample(planes[2],x/2,y/2)-128;
            pixels[k]=clamp(l+2.018f*cb);
            pixels[k+PLANE]=clamp(l-0.391f*cb-0.813f*cr);
            pixels[k+PLANE*2]=clamp(l+1.596f*cr);
        }
    }

    private static float[] values(OrtSession.Result output,String name)throws OrtException{
        FloatBuffer buffer=((OnnxTensor)output.get(name).orElseThrow(IllegalStateException::new)).getFloatBuffer();
        float[] values=new float[buffer.remaining()];buffer.get(values);return values;
    }

    Result analyze(ImageProxy image) throws OrtException {
        prepare(image);
        ArrayList<Box> candidates=new ArrayList<>(), kept=new ArrayList<>();
        try (OnnxTensor t=OnnxTensor.createTensor(env,FloatBuffer.wrap(pixels),SHAPE);
             OrtSession.Result out=face.run(Collections.singletonMap("input",t))) {
            for(int stride:new int[]{8,16,32}) {
                int cols=S/stride;
                float[] cls=values(out,"cls_"+stride),obj=values(out,"obj_"+stride);
                float[] b=values(out,"bbox_"+stride),points=values(out,"kps_"+stride);
                for(int i=0;i<cls.length;i++) {
                    float score=(float)Math.sqrt(Math.max(0,cls[i])*Math.max(0,obj[i]));
                    if(!(score>=0.60f && score<=1))continue;
                    Box box=new Box();box.score=score;
                    box.w=(float)Math.exp(b[i*4+2])*stride;
                    box.h=(float)Math.exp(b[i*4+3])*stride;
                    box.x=(i%cols+b[i*4])*stride-box.w/2;
                    box.y=(i/cols+b[i*4+1])*stride-box.h/2;
                    int p=i*10;
                    float eyes=Math.abs(points[p]-points[p+2]);
                    box.frontal=eyes*stride>4 && Math.abs(points[p+4]-(points[p]+points[p+2])/2)<=eyes*0.32f
                        && Math.abs(points[p+1]-points[p+3])<=eyes*0.35f;
                    if(box.w>0 && box.h>0 && Float.isFinite(box.x+box.y+box.w+box.h)) candidates.add(box);
                }
            }
        }
        candidates.sort((a,b)->Float.compare(b.score,a.score));
        outer:for(Box candidate:candidates) {
            for(Box other:kept) if(candidate.overlap(other)>0.3f)continue outer;
            kept.add(candidate);
            if(kept.size()>=2)break;
        }
        Result result=new Result();
        result.count=kept.size();
        if(result.count==1) {
            Box box=kept.get(0);
            result.score=box.score;result.frontal=box.frontal;
            if(phone!=null)result.nearby=nearby(box);
        }
        return result;
    }

    private float nearby(Box box)throws OrtException{
        float[] mean={103.53f,116.28f,123.675f}, sd={57.375f,57.12f,58.395f};
        for(int i=0;i<pixels.length;i++)pixels[i]=(pixels[i]-mean[i/PLANE])/sd[i/PLANE];
        try(OnnxTensor t=OnnxTensor.createTensor(env,FloatBuffer.wrap(pixels),SHAPE);
            OrtSession.Result out=phone.run(Collections.singletonMap("data",t))) {
            float[] data=values(out,"output");
            int offset=0;float best=0;
            for(int stride:new int[]{8,16,32,64}) {
                int cols=S/stride;
                for(int i=0;i<cols*cols;i++,offset+=112){
                    float score=data[offset+67];
                    if(score<0.25f||score<=best||score>1)continue;
                    float[] d=new float[4];
                    for(int side=0;side<4;side++) {
                        int start=offset+80+side*8;
                        double max=-Double.MAX_VALUE,sum=0,total=0;
                        for(int j=0;j<8;j++)max=Math.max(max,data[start+j]);
                        for(int j=0;j<8;j++){double p=Math.exp(data[start+j]-max);sum+=p*j;total+=p;}
                        d[side]=(float)(stride*sum/total);
                    }
                    float x=(i%cols)*stride+(d[2]-d[0])/2,y=(i/cols)*stride+(d[3]-d[1])/2;
                    if(Math.abs(x-box.x-box.w/2)<=1.65f*box.w && y>=box.y-0.25f*box.h && y<=box.y+3.4f*box.h
                        && Math.max(d[0]+d[2],d[1]+d[3])>=0.17f*box.h)best=score;
                }
            }
            return best;
        }
    }

    @Override public void close() {
        try{if(face!=null)face.close();}catch(OrtException ignored){}
        try{if(phone!=null)phone.close();}catch(OrtException ignored){}
        Arrays.fill(pixels,0);
    }
}
