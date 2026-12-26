<script lang="ts">
  import { STATES, label, summarizeHistory, type ActivitySample, type TrackedState } from "./activity-history";
  import { duration, type Session } from "./lib/session";
  let {session, samples, ru, active, exporting}: {
    session?: Session; samples: ActivitySample[]; ru:boolean; active:boolean; exporting:()=>void
  }=$props();
  let minutes=$state(5);
  let picked=$state<number|null>(null);
  let focused=$state(59);
  function move(event:KeyboardEvent, index:number) {
    const next=({ArrowLeft:index-1, ArrowRight:index+1, Home:0, End:59} as Record<string,number>)[event.key];
    if (next == null) return;
    event.preventDefault();
    const group=(event.currentTarget as HTMLButtonElement).parentElement;
    const target=group?.children.item(Math.max(0, Math.min(59,next))) as HTMLButtonElement | null;
    target?.focus();
  }
  let filter=$state<TrackedState|null>(null);
  const t=(en:string,rus:string)=>ru ? rus : en;
  const colors=["#9a9fa9","#158674","#51a9b0","#d87635","#9572ba","#4679cb","#b99932","#777c8b"];
  const end=$derived(samples.at(-1)?.at ?? Date.now());
  const chart=$derived(summarizeHistory(samples,minutes,end));
  const totals=$derived(session?.stateMs ?? STATES.map(()=>0));
  const startTime=$derived(end-minutes*60000);
  const stamp=(at:number)=>new Date(at).toLocaleTimeString(ru?"ru":"en-GB",{hour12:false});
  const summary=(i:number)=>stamp(startTime+i*chart.binMs)+" · "+(STATES
    .filter(state=>chart.bins[i][state]>0)
    .map(state=>label(state,ru)+" "+(chart.bins[i][state]/1000).toFixed(1)+t(" s"," с"))
    .join(", ") || t("No samples","Нет замеров"));
</script>
<section class="panel activity">
  <div class="stage-head">
    <div><h1>{t("Activity","Активность")}</h1>
      <p class="stage-sub">{active?t("Current session","Текущая сессия"):t("Last session","Последняя сессия")} · {duration(session?.elapsedMs ?? 0)}</p>
    </div>
    <button class="quiet-action" disabled={!samples.length} onclick={exporting}>{t("Export timeline","Экспорт CSV")}</button>
  </div>
  <div class="summary-metrics">
    {#each [[t("Estimated work","Время работы"),totals[1]+totals[2]], [t("Possible phone use","Возможно, телефон"),totals[3]], [t("Possible conversation","Возможный разговор"),totals[5]]] as item}
      <div><p>{item[0]}</p><strong>{duration(Number(item[1]))}</strong></div>
    {/each}
  </div>
  <div class="range">
    <h2>{t("Timeline","Хронология")}</h2>
    {#each [5,15,30,60] as range}
      <button class="text-btn" aria-pressed={minutes===range} onclick={()=>{minutes=range;picked=null;}}>{range} {t("min","мин")}</button>
    {/each}
  </div>
  {#if samples.length < 2}
    <p class="stage-sub">{t("Start monitoring to see time by activity. Gaps are left blank.","Начните наблюдение для разбивки времени по занятиям. Пропуски показаны пустыми участками.")}</p>
  {:else}
    <div class="bars" role="group" aria-label={t("Activity intervals","Интервалы активности")}>
      {#each chart.bins as bin,i}
        <button class:picked={picked===i} aria-label={summary(i)} title={summary(i)}
          tabindex={focused===i?0:-1} onkeydown={e=>move(e,i)}
          onfocus={()=>{focused=i;picked=i;}} onpointerenter={()=>picked=i} onclick={()=>picked=i}>
          {#each STATES as state,j}
            <span style:background={colors[j]} style:height={100*bin[state]/chart.binMs+"%"} style:opacity={!filter||filter===state?1:0.15}></span>
          {/each}
        </button>
      {/each}
    </div>
    <div class="axis"><span>{stamp(startTime)}</span><span>{stamp(end)}</span></div>
    <p class="bin">{summary(picked ?? 59)}</p>
  {/if}
  <div class="legend">
    {#each STATES as state,i}
      <button aria-pressed={filter===state} onclick={()=>filter=filter===state?null:state}>
        <i style:background={colors[i]}></i>{label(state,ru)}<strong>{duration(totals[i])}</strong>
      </button>
    {/each}
  </div>
  <p class="field-note">{t("Totals cover the whole session. The graph samples the last hour. Select a state to highlight it. Speech or a nearby phone alone cannot prove intent.","Итоги за всю сессию. График показывает замеры за последний час. Выберите состояние для подсветки. Речь и близость телефона не доказывают намерения.")}</p>
</section>
<style>
  .summary-metrics,.legend{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,220px),1fr));gap:10px}
  .summary-metrics div{background:var(--paper-2);border-radius:12px;padding:14px}
  .summary-metrics p{font-size:var(--text-base);color:var(--muted)}
  strong{font-variant-numeric:tabular-nums}
  .summary-metrics strong{font-size:var(--text-h2)}
  .range,.axis{display:flex;align-items:center;gap:8px;flex-wrap:wrap;margin:20px 0 10px}
  h2{margin-right:auto}.range button{padding:6px;border-radius:6px;text-decoration:none}
  .range button[aria-pressed=true]{color:var(--paper);background:var(--ink)}
  .bars{display:grid;grid-template-columns:repeat(60,1fr);height:124px;gap:1px}
  .bars button{display:flex;flex-direction:column-reverse;min-width:0;background:var(--paper-2);border:0;padding:0;border-radius:2px}
  .bars span{display:block;width:100%}.bars button.picked{outline:2px solid var(--ink);z-index:1}
  .axis{margin:4px 0;color:var(--muted);justify-content:space-between;font-size:var(--text-sm)}
  .bin{margin:8px 0;font-size:var(--text-base);min-height:1.6em}
  .legend{margin:14px 0;grid-template-columns:repeat(auto-fit,minmax(min(100%,325px),1fr))}
  .legend button{display:flex;align-items:center;gap:9px;flex-wrap:wrap;text-align:left;background:transparent;color:inherit;padding:9px;border:1px solid var(--rule);border-radius:8px;font-size:var(--text-base)}
  .legend button[aria-pressed=true]{border-color:var(--accent);background:var(--paper-2)}
  .legend strong{margin-left:auto}.legend i{width:12px;height:12px;border-radius:50%}
</style>
