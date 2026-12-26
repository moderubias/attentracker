package ro.kiyo.attentracker;

import android.Manifest;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Typeface;
import android.media.*;
import android.net.Uri;
import android.os.*;
import android.view.*;
import android.widget.*;
import androidx.activity.ComponentActivity;
import androidx.camera.core.*;
import androidx.camera.lifecycle.ProcessCameraProvider;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;

/** Foreground only: no services, media files, usage-access grant or network permission. */
public final class MainActivity extends ComponentActivity {
    static { System.loadLibrary("attentracker"); }
    private static native long create();
    private static native void destroy(long id);
    private static native int observe(long id,long time,int faces,float score,long idle,float phone,int speech,int reading);
    private static native long duration(long id,long time,int state);
    private static native int speaking(short[] samples);

    private final ExecutorService analyzer=Executors.newSingleThreadExecutor();
    private final ExecutorService audio=Executors.newSingleThreadExecutor();
    private final Handler ui=new Handler(Looper.getMainLooper());
    private final AtomicInteger voice=new AtomicInteger(-1);
    private final boolean ru=Locale.getDefault().getLanguage().equals("ru");
    private final String[] states=ru?
        new String[]{"Нет данных","Активная работа","Работа или чтение","Возможно, телефон","Несколько лиц","Возможный разговор","Бездействие","Возможно, отошли"}:
        new String[]{"Unknown","Active work","Working or reading","Possible phone use","Multiple faces","Possible conversation","Idle","Possibly away"};
    private final TextView[] counters=new TextView[8];
    private final ProgressBar[] bars=new ProgressBar[8];
    private TextView status,summary,note;
    private Button toggle;
    private CheckBox microphone,reading,input,phone;
    private ProcessCameraProvider provider;
    private long session,origin;
    private volatile long lastTouch,generation;
    private long lastFrame;
    private Vision vision;
    private boolean waitingForPermission;
    private String t(String en,String russian){return ru?russian:en;}
    private int dp(int value){return Math.round(value*getResources().getDisplayMetrics().density);}
    private TextView text(LinearLayout layout,String label,int size,boolean bold){
        TextView view=new TextView(this);view.setText(label);view.setTextSize(size);
        view.setTextColor(Color.rgb(17,48,44));view.setPadding(0,dp(6),0,dp(4));
        if(bold)view.setTypeface(Typeface.DEFAULT_BOLD);layout.addView(view);return view;
    }
    private CheckBox option(LinearLayout layout,String label){
        CheckBox view=new CheckBox(this);view.setText(label);view.setMinHeight(dp(44));layout.addView(view);return view;
    }
    @Override public void onCreate(Bundle saved) {
        super.onCreate(saved);
        LinearLayout shell=new LinearLayout(this);shell.setOrientation(LinearLayout.VERTICAL);
        shell.setBackgroundColor(Color.rgb(247,251,249));
        shell.setOnApplyWindowInsetsListener((view,insets)->{
            view.setPadding(dp(20),insets.getSystemWindowInsetTop()+dp(8),dp(20),insets.getSystemWindowInsetBottom()+dp(8));return insets;
        });
        text(shell,"Attentracker",25,true);
        status=text(shell,t("Ready","Можно начинать"),21,true);
        summary=text(shell,t("Camera off","Камера выключена"),15,false);
        ScrollView scroll=new ScrollView(this);
        shell.addView(scroll,new LinearLayout.LayoutParams(-1,0,1));
        LinearLayout layout=new LinearLayout(this);layout.setOrientation(LinearLayout.VERTICAL);scroll.addView(layout);
        text(layout,t("Local processing. No recordings. Switching apps stops monitoring.","Обработка на устройстве без записи. Переход в другое приложение завершает сессию."),14,false);
        reading=option(layout,t("Count screen-facing reading as work","Чтение у экрана считать работой"));
        input=option(layout,t("Use touches inside this app","Учитывать касания внутри приложения"));
        phone=option(layout,t("Detect nearby phone · NanoDet","Телефон рядом · NanoDet"));
        microphone=option(layout,t("Detect speech · microphone","Речь · микрофон"));
        note=text(layout,t("Estimates do not measure intent or productivity.","Оценки не определяют намерения или продуктивность."),14,false);
        for(int i=0;i<8;i++){
            int state=i;
            counters[i]=text(layout,states[i]+"   00:00:00",15,true);
            counters[i].setOnClickListener(v->Toast.makeText(this,v.getContentDescription(),Toast.LENGTH_SHORT).show());
            counters[i].setContentDescription(counters[i].getText());
            bars[i]=new ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal);
            bars[i].setMax(1000);layout.addView(bars[i],new LinearLayout.LayoutParams(-1,dp(8)));
        }
        toggle=new Button(this);toggle.setText(t("Start monitoring","Начать наблюдение"));
        toggle.setOnClickListener(v->{if(session==0)requestStart();else finishSession(t("Stopped","Остановлено"));});
        shell.addView(toggle,new LinearLayout.LayoutParams(-1,dp(52)));
        TextView brand=text(shell,t("Developed by the Kiyoro team","Разработано командой Kiyoro"),14,true);
        brand.setGravity(Gravity.END|Gravity.CENTER_VERTICAL);brand.setMinHeight(dp(44));brand.setCompoundDrawablePadding(dp(7));
        brand.setCompoundDrawablesWithIntrinsicBounds(0,0,R.drawable.kiyoro,0);
        brand.setOnClickListener(v->{
            try{startActivity(new Intent(Intent.ACTION_VIEW,Uri.parse("https://kiyo.ro")));}catch(android.content.ActivityNotFoundException e){Toast.makeText(this,"https://kiyo.ro",Toast.LENGTH_LONG).show();}
        });
        setContentView(shell);
    }

    private boolean allowed(String permission){return checkSelfPermission(permission)==PackageManager.PERMISSION_GRANTED;}
    private void requestStart(){
        if(!allowed(Manifest.permission.CAMERA)||microphone.isChecked()&&!allowed(Manifest.permission.RECORD_AUDIO)){
            waitingForPermission=true;
            requestPermissions(microphone.isChecked()?new String[]{Manifest.permission.CAMERA,Manifest.permission.RECORD_AUDIO}:new String[]{Manifest.permission.CAMERA},7);
        }else begin();
    }
    @Override public void onRequestPermissionsResult(int code,String[] permissions,int[] results){
        super.onRequestPermissionsResult(code,permissions,results);
        if(code!=7||!waitingForPermission)return;
        waitingForPermission=false;
        if(!allowed(Manifest.permission.CAMERA)||microphone.isChecked()&&!allowed(Manifest.permission.RECORD_AUDIO)){
            status.setText(t("Permission denied","Нет разрешения"));return;
        }
        if(getLifecycle().getCurrentState().isAtLeast(androidx.lifecycle.Lifecycle.State.STARTED))begin();
    }

    private void begin(){
        if(session!=0)return;
        final boolean withPhone=phone.isChecked(),withReading=reading.isChecked(),withInput=input.isChecked();
        long token=++generation;
        session=create();origin=lastTouch=SystemClock.elapsedRealtime();
        if(session==0){status.setText(t("Session failed","Ошибка сессии"));return;}
        long handle=session,start=origin;
        for(CheckBox box:new CheckBox[]{microphone,reading,input,phone})box.setEnabled(false);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        toggle.setText(t("Stop","Остановить"));
        status.setText(t("Starting camera","Запуск камеры"));
        note.setText(t("Monitoring this screen only","Наблюдение только на этом экране"));
        voice.set(-1);render();
        var future=ProcessCameraProvider.getInstance(this);
        future.addListener(()->{
            if(token!=generation)return;
            try{
                provider=future.get();
                if(!provider.hasCamera(CameraSelector.DEFAULT_FRONT_CAMERA))throw new IllegalStateException("Front camera unavailable");
                ImageAnalysis analysis=new ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .setTargetResolution(new android.util.Size(640,480)).build();
                analysis.setAnalyzer(analyzer,frame->{
                    try{
                        long now=SystemClock.elapsedRealtime();
                        if(token!=generation||now-lastFrame<250)return;
                        lastFrame=now;
                        if(vision==null)vision=new Vision(getAssets(),withPhone);
                        Vision.Result r=vision.analyze(frame);
                        if(token!=generation)return;
                        int state=observe(handle,now-start,r.count,r.score,withInput?Math.max(0,now-lastTouch):-1,
                            r.nearby,voice.get(),withReading&&r.frontal?1:0);
                        ui.post(()->{if(token==generation && state>=0)status.setText(states[state]);});
                    }catch(Exception e){fail(token,e);}finally{frame.close();}
                });
                provider.bindToLifecycle(this,CameraSelector.DEFAULT_FRONT_CAMERA,analysis);
                if(microphone.isChecked())audio.execute(()->listen(token));
            }catch(Exception e){fail(token,e);}
        },ui::post);
    }
    private void fail(long token,Exception error){
        ui.post(()->{if(token==generation)finishSession(t("Check camera or model","Проверьте камеру и модель")+" · "+error.getClass().getSimpleName());});
    }
    @android.annotation.SuppressLint("MissingPermission")
    private void listen(long token){
        AudioRecord recorder=null;
        try{
            int min=AudioRecord.getMinBufferSize(16000,AudioFormat.CHANNEL_IN_MONO,AudioFormat.ENCODING_PCM_16BIT);
            recorder=new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION,16000,AudioFormat.CHANNEL_IN_MONO,AudioFormat.ENCODING_PCM_16BIT,Math.max(min,3200));
            if(token!=generation)return;
            recorder.startRecording();
            short[] samples=new short[320];int bits=0;
            while(token==generation){
                int n=recorder.read(samples,0,samples.length);
                if(n<=0)throw new IllegalStateException();
                if(n!=samples.length)continue;
                int decision=speaking(samples);
                if(decision<0)throw new IllegalStateException();
                bits=((bits<<1)|decision)&0x01ffffff;
                if(token==generation)voice.set(Integer.bitCount(bits)>=9?1:0);
            }
        }catch(Exception e){ui.post(()->{if(token==generation){voice.set(-1);note.setText(t("Microphone unavailable","Микрофон недоступен"));}});}
        finally{if(recorder!=null)recorder.release();}
    }
    private String time(long millis){long s=millis/1000;return String.format(Locale.ROOT,"%02d:%02d:%02d",s/3600,s/60%60,s%60);}
    private void render(){
        if(session==0)return;
        long elapsed=SystemClock.elapsedRealtime()-origin,work=0;
        for(int i=0;i<8;i++){
            long total=Math.max(0,duration(session,elapsed,i));
            if(i==1||i==2)work+=total;
            counters[i].setText(states[i]+"   "+time(total));
            int permille=(int)(total*1000/Math.max(1,elapsed));
            bars[i].setProgress(permille);
            counters[i].setContentDescription(counters[i].getText()+" · "+permille/10+"%");
        }
        summary.setText(t("Work ","Работа ")+time(work)+"  /  "+time(elapsed));
        ui.postDelayed(tick,500);
    }
    private final Runnable tick=this::render;
    private void finishSession(String message){
        if(session==0)return;
        ++generation;
        if(provider!=null)provider.unbindAll();
        render();ui.removeCallbacks(tick);destroy(session);session=0;
        analyzer.execute(()->{if(vision!=null)vision.close();vision=null;lastFrame=0;});
        for(CheckBox box:new CheckBox[]{microphone,reading,input,phone})box.setEnabled(true);
        getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        status.setText(message);toggle.setText(t("New session","Новая сессия"));
    }
    @Override public void onUserInteraction(){super.onUserInteraction();lastTouch=SystemClock.elapsedRealtime();}
    @Override protected void onPause(){finishSession(t("Stopped","Остановлено"));super.onPause();}
    @Override protected void onDestroy(){analyzer.shutdown();audio.shutdown();super.onDestroy();}
}
