<script lang="ts">
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import ActivityInsights from "./ActivityInsights.svelte";
  import {STATES, label, type ActivitySample, type TrackedState} from "./activity-history";
  import logo from "./assets/kiyoro.svg";
  import { duration, loadHistory, storeHistory, type Session } from "./lib/session";
  import { cubicOut, cubicIn } from "svelte/easing";
  import { invoke } from "@tauri-apps/api/core";
  import {
    appearance,
    applyAppearance,
    persistAppearance,
    resetAppearance,
    clampTextScale,
    themes,
    accents,
    type ThemeId,
    type AccentId,
    type DensityId,
    type MotionId,
  } from "./lib/appearance.svelte";

  type Phase = "stopped" | "starting" | "running" | "stopping" | "error";
  type Presence = "unknown" | "no_face" | "face_present" | "multiple_faces";
  type ActivityState = TrackedState;
  type Snapshot = {
    phase: Phase;
    modelInputSide?: number;
    intervalMs?: number;
    inputEnabled?: boolean;
    phoneEnabled?: boolean;
    microphoneEnabled?: boolean;
    microphoneError?: string | null;
    phoneError?: string | null;
    speech?: boolean | null;
    phoneScore?: number | null;
    previewEnabled?: boolean;
    session?: Session;
    observationAgeMs?: number;
    captureAgeMs?: number;
    presence: Presence;
    activityState: ActivityState;
    inputSource: string | null;
    cameraIndex: number | null;
    cameraFormat: string | null;
    framesAnalyzed: number;
    faceCount: number | null;
    bestConfidence: number | null;
    lastObservedAtMs: number | null;
    lastAnalysisMs: number | null;
    lastCaptureMs: number | null;
    lastDecodeMs: number | null;
    lastPreprocessMs: number | null;
    lastInferenceMs: number | null;
    lastPostprocessMs: number | null;
    lastPreviewMs: number | null;
    lastObservationPeriodMs: number | null;
    lastPreviewError: string | null;
    lastError: string | null;
  };
  type FaceOverlay = {
    bbox: [number, number, number, number];
    landmarks: [number, number][];
    confidence: number;
  };
  type FramePreview = {
    sequence: number;
    width: number;
    height: number;
    dataUrl: string;
    faces: FaceOverlay[];
    detectionSequence: number | null;
    detectionAgeMs: number | null;
  };

  const empty: Snapshot = {
    phase: "stopped", presence: "unknown", activityState: "unknown",
    inputSource: null, cameraIndex: null, cameraFormat: null,
    framesAnalyzed: 0, faceCount: null, bestConfidence: null,
    lastObservedAtMs: null, lastAnalysisMs: null, lastCaptureMs: null,
    lastDecodeMs: null, lastPreprocessMs: null, lastInferenceMs: null,
    lastPostprocessMs: null, lastPreviewMs: null, lastObservationPeriodMs: null,
    lastPreviewError: null, lastError: null
  };

  let snapshot = $state<Snapshot>(empty);
  let preview = $state<FramePreview | null>(null);
  let previewEnabled = $state(false);
  let mirror = $state(false);
  let analyzed = $state(false);
  let cameraIndex = $state<number | undefined>();
  let intervalMs = $state(250);
  let modelInputSide = $state(320);
  let commandPending = $state(false);
  let commandError = $state<string | null>(null);
  let lastPreviewSequence = 0;
  let polling = false;
  let previewPolling = false;
  let previewEpoch = 0;
  let lastRenderedSequence = 0;

  // Counters only: no images or raw frame contents enter telemetry.
  function emptyMetrics() {
    return {
      polls: 0, busySkips: 0, pollErrors: 0,
      previewRequests: 0, previewUpdates: 0,
      previewNoChange: 0, previewErrors: 0, renderedImages: 0,
      statusLatencySumMs: 0, statusLatencyMaxMs: 0,
      previewLatencySumMs: 0, previewLatencyMaxMs: 0,
      previewPayloadChars: 0
    };
  }
  let metrics = emptyMetrics();

  async function reportFrontendTelemetry() {
    const report = {
      ...metrics,
      lastReceivedSequence: lastPreviewSequence,
      lastRenderedSequence,
      previewEnabled,
      phase: snapshot.phase
    };
    metrics = emptyMetrics();
    if (report.polls === 0 && report.busySkips === 0 && report.renderedImages === 0) return;
    try {
      await invoke("report_frontend_telemetry", { report });
    } catch (error) {
      console.warn("Failed to report numeric frontend diagnostics", error);
    }
  }

  function previewImageLoaded() {
    if (previewEnabled && preview) {
      lastRenderedSequence = preview.sequence;
      metrics.renderedImages += 1;
    }
  }

  let busy = $derived(
    snapshot.phase === "starting" ||
    snapshot.phase === "running" ||
    snapshot.phase === "stopping"
  );
  function language() {
    try { return (localStorage.getItem("attentracker.language") || navigator.language).startsWith("ru"); }
    catch { return navigator.language.startsWith("ru"); }
  }
  let ru = $state(language());
  const t = (en: string, russian: string) => ru ? russian : en;
  let storageWarning = $state(false);
  let tray = $state(false);
  let trayPending = $state(false);
  let paused = $state(false);
  let exported = $state("");
  async function toggleTray() {
    trayPending = true;
    try {
      commandError = "";
      await call("set_tray", {enabled: !tray, russian: ru});
      tray = !tray;
    } catch (e) { commandError = String(e); }
    finally { trayPending = false; }
  }
  async function exportHistory() {
    commandError = "";
    try { exported = await call<string>("export_csv", {rows: $state.snapshot(history.rows)}); }
    catch (e) { commandError = String(e); }
  }
  let confirmClear = $state(false);
  let history = $state(loadHistory());
  let rememberSession = false;
  function saveHistory() {
    try { storeHistory(history.enabled, history.rows); }
    catch { storageWarning = true; }
  }
  let cameras = $state<[number, string][]>([]);
  let sizes = $state<number[]>([]);
  let manual = $state(false);
  let listing = $state(false);
  let cameraError = $state("");
  let inputEnabled = $state(false);
  let readingEnabled = $state(false);
  let microphoneEnabled = $state(false);
  let phoneEnabled = $state(false);
  let phoneAvailable = $state(false);
  let timeline = $state.raw<ActivitySample[]>([]);
  let timelineFile = $state("");
  async function exportTimeline() {
    try {
      timelineFile = await call<string>("export_timeline", {samples:timeline});
    } catch (e) {commandError = String(e);}
  }
  async function openKiyoro(event: MouseEvent) {
    if (!("__TAURI_INTERNALS__" in window)) return;
    event.preventDefault();
    try { await call("open_kiyoro"); }
    catch (e) {commandError=String(e);}
  }
  let connectionError = $state("");
  let previewError = $state("");
  let stopping = $state(false);
  let previewPending = $state(false);
  let viewHost: HTMLElement;
  let lastImageAt = 0;
  let frozen = $state(false);
  let sessionEpoch = 0;
  let lastPoll = 0;
  let stale = $derived((snapshot.phase==="starting" && (snapshot.session?.elapsedMs ?? 0)>5000) || (snapshot.captureAgeMs ?? 0) > 2000 ||
    (snapshot.observationAgeMs ?? 0) > Math.max(2000, (snapshot.intervalMs ?? 0) * 3));
  let unknownLink = $derived(Boolean(connectionError));
  let phaseName = $derived(unknownLink ? t("Connection lost","Нет связи") :
    stale && busy ? t("No fresh frames","Нет новых кадров") :
    ({stopped:t("Stopped","Остановлено"), starting:t("Opening camera","Запуск камеры"),
      running:t("Camera on","Камера работает"), stopping:t("Stopping","Остановка"),
      error:t("Error","Ошибка")})[snapshot.phase]);
  let presenceName = $derived(({ unknown:t("Waiting for data","Ждём данные"), no_face:t("No face detected","Лицо не обнаружено"),
    face_present:t("One face visible","Видно одно лицо"), multiple_faces:t("Multiple faces","Несколько лиц") })[snapshot.presence]);
  let activityName = $derived(unknownLink || stale ? t("No fresh data","Нет свежих данных") :
    snapshot.phase !== "running" ? phaseName : label(snapshot.activityState, ru));
  let inputName = $derived(!(busy ? snapshot.inputEnabled : inputEnabled) ? t("Off","Отключён")
    : !busy ? t("On at start","При запуске") : (snapshot.inputSource ? (snapshot.inputSource.startsWith("wayland") ? "Wayland" : snapshot.inputSource) : t("Unavailable · camera only","Недоступен · только камера")));
  let details = $derived(connectionError || commandError || snapshot.lastError || previewError || snapshot.lastPreviewError || cameraError);
  function explain(message: string) {
    if (connectionError) return t("Camera state unknown. Retry or stop monitoring.","Состояние камеры неизвестно. Повторите запрос или остановите наблюдение.");
    if (/timed out|timeout/i.test(message)) return t("No response. Check the camera and retry.","Нет ответа. Проверьте камеру и повторите.");
    if (/yunet|onnx|model/i.test(message)) return t("Model unavailable. Check ATTENT_MODEL_PATH or try 640 px.","Модель недоступна. Проверьте ATTENT_MODEL_PATH или выберите 640 пикселей.");
    if (/permission|denied|os error 13/i.test(message)) return t("Allow camera access in system settings.","Разрешите доступ к камере в настройках системы.");
    if (/busy|os error 16/i.test(message)) return t("Close other apps using this camera.","Закройте приложения, которые используют камеру.");
    if (/format|encoding/i.test(message)) return t("Unsupported format. Choose another device.","Формат не поддерживается. Выберите другую камеру.");
    if (previewError || snapshot.lastPreviewError) return t("Preview interrupted. Check monitoring status.","Просмотр прерван. Проверьте состояние наблюдения.");
    if (/device|camera|v4l|no such file/i.test(message)) return t("Camera unavailable. Connect it and refresh the list.","Камера недоступна. Подключите её и обновите список.");
    return t("Command failed. Check details and retry.","Команда не выполнена. Проверьте подробности и повторите.");
  }
  async function call<T>(cmd: string, args?: Record<string, unknown>, timeout = 3500): Promise<T> {
    let timer: number | undefined;
    try {
      return await Promise.race([invoke<T>(cmd, args), new Promise<T>((_, reject) => {
        timer = window.setTimeout(() => reject(new Error(cmd + " timeout")), timeout);
      })]);
    } finally { clearTimeout(timer); }
  }
  async function devices() {
    if (listing || busy || commandPending) return;
    listing = true;
    cameraError = "";
    try {
      sizes = await call<number[]>("model_sizes");
      if (!sizes.includes(modelInputSide)) modelInputSide = sizes[0];
      const choices = await call<[number,string][]>("camera_devices");
      const selected = cameras.find(([id]) => id === cameraIndex);
      cameras = choices;
      if (!manual && !choices.some(([id,name]) => id === cameraIndex && name === selected?.[1])) {
        cameraIndex = !selected && choices.length === 1 ? choices[0][0] : undefined;
      }
    } catch (e) { cameraError = String(e); cameras = []; }
    finally { listing = false; }
  }
  // ——— Views ————————————————————————————————————————————————

  const views = [
    { id: "observe", label: "Observation" },
    { id: "activity", label:"Activity" },
    { id: "profile", label: "Profiler" },
    { id: "settings", label: "Settings" }
  ] as const;
  type ViewId = (typeof views)[number]["id"];
  const viewOrder: ViewId[] = views.map((view) => view.id);

  let activeView = $state<ViewId>("observe");
  let direction = $state(1);
  function go(next: ViewId) {
    const to = viewOrder.indexOf(next);
    const from = viewOrder.indexOf(activeView);
    if (to === from) return;
    direction = to > from ? 1 : -1;
    if (next !== "observe" && (previewEnabled || previewPending)) void hidePreview();
    activeView = next;
    viewHost?.scrollTo(0,0);
  }

  // ——— Motion preferences ———————————————————————————————————

  let osReducedMotion = $state(false);

  function motionDuration(base: number): number {
    if (osReducedMotion || appearance.motion === "still") return 0;
    if (appearance.motion === "brisk") return Math.round(base * 0.75);
    return base;
  }

  let canStart = $derived(
    !busy && !commandPending && !stopping && !connectionError && !listing &&
    cameraIndex != null && cameraIndex <= 4294967295 && (manual || cameras.some(([id]) => id === cameraIndex)) &&
    Number.isInteger(cameraIndex) && cameraIndex >= 0 &&
    Number.isInteger(intervalMs) && intervalMs >= 0 && intervalMs <= 60_000 &&
    sizes.includes(modelInputSide)
  );
  let observedFps = $derived(
    snapshot.lastObservationPeriodMs && snapshot.lastObservationPeriodMs > 0
      ? 1000 / snapshot.lastObservationPeriodMs
      : null
  );
  let unthrottledEstimate = $derived(
    snapshot.lastAnalysisMs && snapshot.lastAnalysisMs > 0
      ? 1000 / snapshot.lastAnalysisMs
      : null
  );

  function fmt(ms: number | null): string {
    return ms == null ? "—" : ms < 10 ? ms.toFixed(1) : ms.toFixed(0);
  }

  // These stages run on the analyzer thread. Camera acquisition and JPEG
  // decode now run concurrently and must not be added to ML pass latency.
  let stages = $derived([
    { label: t("Tensor preparation","Подготовка тензора"), ms: snapshot.lastPreprocessMs },
    { label: t("YuNet inference","Анализ YuNet"), ms: snapshot.lastInferenceMs },
    { label: t("YuNet decode / NMS","Обработка / NMS"), ms: snapshot.lastPostprocessMs }
  ]);
  let totalStages = $derived(stages.reduce((sum, part) => sum + (part.ms ?? 0), 0));

  function clearImage() {
    previewEpoch++;
    previewEnabled = false;
    preview = null;
    frozen = false;
    lastPreviewSequence = lastRenderedSequence = 0;
  }
  async function hidePreview() {
    clearImage();
    try { await call("set_preview_enabled", { enabled: false }); }
    catch (e) { previewError = String(e); }
  }
  async function refresh() {
    if (polling) { metrics.busySkips++; return; }
    polling = true;
    const epoch = sessionEpoch;
    const imageEpoch = previewEpoch;
    const started = lastPoll = performance.now();
    metrics.polls++;
    try {
      const current = await call<Snapshot>("monitor_status");
      if (epoch !== sessionEpoch) return;
      const ended = busy && (current.phase === "stopped" || current.phase === "error");
      if (current.phase === "running" && current.framesAnalyzed > snapshot.framesAnalyzed && current.lastObservedAtMs != null) {
        const at = current.lastObservedAtMs;
        if (at > (timeline.at(-1)?.at ?? 0)) {
          const recent = timeline.filter(v=>v.at >= at-3_600_000).slice(-9_999);
          timeline = [...recent,{at,state:current.activityState,presence:current.presence}];
        }
      }
      snapshot = current;
      connectionError = "";
      const ms = performance.now() - started;
      metrics.statusLatencySumMs += ms;
      metrics.statusLatencyMaxMs = Math.max(metrics.statusLatencyMaxMs, ms);
      if (ended && rememberSession && history.enabled && current.framesAnalyzed && current.session) {
        const {elapsedMs, oneMs, multipleMs, absentMs, unknownMs, inputMs} = current.session;
        history.rows = [{ended:Date.now(),stateMs:current.session.stateMs,elapsedMs,oneMs,multipleMs,absentMs,unknownMs,inputMs},...history.rows].slice(0,100);
        saveHistory();
      }
      if (current.phase !== "running" || (current.previewEnabled === false && !previewPending && imageEpoch === previewEpoch)) {
        if (previewEnabled || preview) clearImage();
      }
      if (current.previewEnabled && !previewEnabled && !previewPending) void hidePreview();
    } catch (e) {
      if (epoch === sessionEpoch) {
        metrics.pollErrors++;
        connectionError = String(e);
        if (previewEnabled || previewPending) void hidePreview();
      }
    } finally { polling = false; }
  }
  async function refreshPreview() {
    if (!previewEnabled || activeView !== "observe" || document.hidden || snapshot.phase !== "running") return;
    if (performance.now() - lastImageAt > 2000) { frozen = true; preview = null; }
    if (previewPolling) return;
    previewPolling = true;
    const epoch = previewEpoch;
    metrics.previewRequests++;
    const begun = performance.now();
    try {
      const next = await call<FramePreview | null>("monitor_preview", {afterSequence:lastPreviewSequence}, 1800);
      if (epoch !== previewEpoch) return;
      previewError = "";
      const elapsed = performance.now() - begun;
      metrics.previewLatencySumMs += elapsed;
      metrics.previewLatencyMaxMs = Math.max(metrics.previewLatencyMaxMs, elapsed);
      if (next && next.sequence > lastPreviewSequence) {
        lastPreviewSequence = next.sequence;
        metrics.previewUpdates++;
        metrics.previewPayloadChars += next.dataUrl.length;
        lastImageAt = performance.now();
        frozen = false;
        preview = next;
      } else metrics.previewNoChange++;
    } catch (e) {
      metrics.previewErrors++;
      if (epoch === previewEpoch) { previewError = String(e); void hidePreview(); }
    } finally { previewPolling = false; }
  }
  async function start() {
    if (!canStart) return;
    clearImage();
    const epoch = ++sessionEpoch;
    commandPending = true;
    commandError = previewError = cameraError = "";
    paused = false;
    rememberSession = history.enabled;
    try {
      await call("start_monitor", {
        cameraIndex,intervalMs,modelInputSide,inputEnabled,phoneEnabled,microphoneEnabled,readingEnabled,
        cameraName: manual ? null : cameras.find(([id])=>id===cameraIndex)?.[1]
      });
      if (epoch === sessionEpoch) {
        timeline=[];timelineFile="";
        snapshot = {...empty, phase:"starting", inputEnabled, cameraIndex:cameraIndex ?? null};
        await refresh();
      }
    } catch (e) { if (epoch === sessionEpoch) commandError = String(e); }
    finally { if (epoch === sessionEpoch) commandPending = false; }
  }
  async function stop() {
    if (stopping) return;
    sessionEpoch++;
    clearImage();
    stopping = true;
    commandPending = false;
    commandError = previewError = "";
    try {
      await call("stop_monitor");
      await refresh();
    } catch (e) { connectionError = String(e); }
    finally { stopping = false; }
  }
  async function togglePreview() {
    previewError = "";
    if (previewEnabled) { await hidePreview(); return; }
    if (previewPending || activeView !== "observe" || document.hidden || snapshot.phase !== "running") return;
    const epoch = ++previewEpoch;
    previewPending = true;
    try {
      await call("set_preview_enabled", {enabled:true,analyzed});
      if (epoch !== previewEpoch || document.hidden || snapshot.phase !== "running") { await hidePreview(); return; }
      previewEpoch++;
      lastImageAt = performance.now();
      previewEnabled = true;
      void refreshPreview();
    } catch (e) { previewError = String(e); void hidePreview(); }
    finally { previewPending = false; }
  }
  $effect(() => {
    const current = $state.snapshot(appearance);
    applyAppearance(current);
    if (!persistAppearance(current)) storageWarning = true;
  });
  $effect(() => {
    document.documentElement.lang = ru ? "ru" : "en";
    try { localStorage.setItem("attentracker.language", ru ? "ru" : "en"); }
    catch { storageWarning = true; }
  });
  onMount(() => {
    const query = window.matchMedia("(prefers-reduced-motion: reduce)");
    const motion = () => { osReducedMotion = query.matches; };
    motion();
    query.addEventListener("change",motion);
    const visibility = () => {
      if (document.hidden) void hidePreview();
      else void refresh();
    };
    document.addEventListener("visibilitychange",visibility);
    window.addEventListener("pagehide",hidePreview);
    if (history.enabled) saveHistory();
    void call<boolean>("phone_available").then(v=>phoneAvailable=v).catch(()=>phoneAvailable=false);
    void devices();
    void refresh();
    const timer = window.setInterval(() => {
      if (busy || commandPending || unknownLink || performance.now()-lastPoll > 2500) void refresh();
    },400);
    const previewTimer = window.setInterval(() => { void refreshPreview(); },80);
    const diagnosticsTimer = window.setInterval(() => { if (busy) void reportFrontendTelemetry(); },5000);
    return () => {
      [timer, previewTimer, diagnosticsTimer].forEach(id => window.clearInterval(id));
      document.removeEventListener("visibilitychange",visibility);
      window.removeEventListener("pagehide",hidePreview);
      query.removeEventListener("change",motion);
      void hidePreview();
    };
  });
</script>

<svelte:head>
  <title>Attentracker — Observation Studio</title>
</svelte:head>

<div class="app" class:large={appearance.textScale > 125}>
  <header class="topbar">
    <div class="identity">
      <div class="monogram" aria-hidden="true">a<span>.</span></div>
      <div>
        <p class="brand">attentracker <span class="brand-section">/ studio</span></p>
        <p class="brand-subtitle">{t("Local computer vision","Локальный анализ")}</p>
      </div>
    </div>

    <nav class="tabs" aria-label={t("Studio views","Разделы")}>
      {#each views as view (view.id)}
        <button
          class="tab"
          class:active={activeView === view.id}
          aria-current={activeView === view.id ? "page" : undefined}
          onclick={() => go(view.id)}
        >{t(view.label, ["Наблюдение","Активность","Анализ","Настройки"][viewOrder.indexOf(view.id)])}</button>
      {/each}
    </nav>

    <div class="top-status" aria-hidden="true">
      <span class="privacy-chip" title="Frames and telemetry stay on this device">{t("Local only","Локально")}</span>
      <span class="phase" data-phase={snapshot.phase}>{phaseName}</span>
    </div>
  </header>

  <main class="view-host" bind:this={viewHost}>
    {#key activeView}
      <div
        class="view"
        in:fly={{ x: 28 * direction, duration: motionDuration(320), easing: cubicOut, opacity: 0 }}
        out:fly={{ x: -22 * direction, duration: motionDuration(140), easing: cubicIn, opacity: 0 }}
      >
        {#if activeView === "observe"}
          <!-- ————— Observation ————— -->
          <div class="observe-grid">
            <section class="panel stage" aria-label={t("Observation","Наблюдение")}>
              <div class="stage-head">
                <div>
                  <h1>{busy ? activityName : t("Camera monitoring","Наблюдение")}</h1>
                  <p class="stage-sub">{busy ? t("Face detection estimates presence, not identity or productivity.","Детектор оценивает присутствие. Он не определяет личность или продуктивность.") : t("The camera starts on your command. Frames stay in memory on this device.","Камера включается по вашей команде. Кадры остаются в памяти устройства.")}</p>
                </div>
                {#if preview}<span class="frame-tag">#{preview.sequence}</span>{/if}
              </div>

              {#if !busy && !inputEnabled && !readingEnabled}
                <p class="field-note setup-note">{t("To count work time, enable system idle or reading mode. With both off, the camera alone cannot confirm work.","Для учёта работы включите сигнал простоя системы или чтение. Одна камера без этих настроек не подтверждает работу.")}</p>
              {/if}
              {#if previewEnabled && preview}
                {@const frame = preview}
                <div class="viewport" class:mirrored={mirror} style:aspect-ratio={frame.width + "/" + frame.height}>
                  <img class="viewport-image" src={frame.dataUrl} alt={analyzed ? t("Analyzed camera frame","Обработанный кадр") : t("Live local camera","Изображение с камеры")} onload={previewImageLoaded} />
                  <svg class="detection-overlay" viewBox={"0 0 "+frame.width+" "+frame.height} aria-hidden="true">
                    {#each frame.faces as face, index}
                      {@const [x,y,w,h] = face.bbox}
                      {@const left = mirror ? frame.width-x-w : x}
                      {@const tagWidth = Math.min(115,frame.width)}
                      {@const labelX = Math.max(0,Math.min(frame.width-tagWidth,left))}
                      {@const labelY = Math.max(0,Math.min(frame.height-25,y < 26 ? y : y-26))}
                      <g transform={"translate("+left+" "+y+")"}>
                        <rect class="face-rectangle" width={w} height={h} rx="4" />
                      </g>
                      <g transform={"translate("+labelX+" "+labelY+")"}>
                        <rect class="face-label-background" width={tagWidth} height="25" rx="4" />
                        <text class="face-label" x="7" y="17">
                          {t("Face","Лицо")} {index+1} · {Math.round(face.confidence*100)}%
                        </text>
                      </g>
                      {#each face.landmarks as point}
                        <circle class="landmark" cx={mirror ? frame.width-point[0] : point[0]} cy={point[1]} r="3.2" />
                      {/each}
                    {/each}
                  </svg>
                </div>
                <p class="stage-sub">{analyzed ? t("Analyzed frame · exact overlay","Обработанный кадр · точная разметка") :
                  frame.detectionSequence == null ? t("No recent overlay. Hide the preview and select analyzed frames for exact boxes.","Нет свежей разметки. Скройте просмотр и выберите обработанные кадры для точных рамок.") :
                  t("Overlay from frame ","Разметка кадра ") + "#" + frame.detectionSequence + " · Δ " + Math.round(frame.detectionAgeMs ?? 0) + t(" ms"," мс")}</p>
              {:else}
                <div class="preview-rest">
                  <svg width="42" height="42" viewBox="0 0 64 64" fill="none" aria-hidden="true">
                    <rect x="11" y="20" width="33" height="25" rx="5" stroke="currentColor" stroke-width="2"/>
                    <path d="M44 27 55 20v25L44 38V27Z" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>
                  </svg>
                  <div>
                    <strong>{frozen ? (analyzed ? t("Waiting for next analysis","Ждём следующий анализ") : t("No new frames","Нет новых кадров")) : previewEnabled ? t("Waiting for frames","Ожидание кадров") : t("Preview hidden","Изображение скрыто")}</strong>
                    <p>{busy ? t("Hiding the preview keeps analysis running. Stop releases the camera.","Скрытие изображения не останавливает анализ. Для отключения камеры нажмите «Остановить».") : t("You can enable preview after starting.","Просмотр можно включить после запуска.")}</p>
                  </div>
                </div>
              {/if}
              {#if busy}
                <div class="stage-toolbar">
                  <button class:enabled={previewEnabled} class="preview-toggle" onclick={togglePreview} aria-pressed={previewEnabled} disabled={previewPending || snapshot.phase !== "running" || unknownLink}>
                    <span class="toggle-dot" aria-hidden="true"></span>
                    {previewEnabled ? t("Hide camera preview","Скрыть изображение") : t("Show camera preview","Показать изображение")}
                  </button>
                  {#if !previewEnabled}
                    <label class="mirror-option"><input type="checkbox" bind:checked={analyzed} disabled={previewPending} />{t("Analyzed frames only","Только обработанные кадры")}</label>
                  {:else}
                    <label class="mirror-option"><input type="checkbox" bind:checked={mirror} />{t("Mirror view","Зеркало")}</label>
                  {/if}
                </div>
                {#if !snapshot.inputSource && !readingEnabled && snapshot.phase === "running"}
                  <p class="field-note">{t("No idle signal. Enable reading mode or check input support before your next session.","Нет сигнала ввода. Перед следующей сессией проверьте поддержку простоя или включите режим чтения.")}</p>
                {/if}
                <p class="stage-sub">{snapshot.cameraFormat ?? t("Waiting for first frame","Ожидаем первый кадр")}</p>
              {/if}
              {#if snapshot.session && snapshot.framesAnalyzed > 0}
                {@const s = snapshot.session}
                <div class="totals">
                  <h2>{busy ? t("This session","Текущая сессия") : t("Last session","Последняя сессия")} · {duration(s.elapsedMs)}</h2>
                  <div class="distribution" aria-hidden="true">
                    {#each [s.oneMs,s.multipleMs,s.absentMs,s.unknownMs] as value}
                      <span style:width={100*value/Math.max(1,s.elapsedMs)+"%"}></span>
                    {/each}
                  </div>
                  <dl>
                    {#each [[t("One face","Одно лицо"),s.oneMs],[t("Multiple faces","Несколько лиц"),s.multipleMs],[t("No face","Нет лица"),s.absentMs],[t("Unknown","Нет данных"),s.unknownMs],[t("Input signal available","Данные ввода доступны"),s.inputMs]] as item}
                      <div><dt>{item[0]}</dt><dd>{duration(Number(item[1]))}</dd></div>
                    {/each}
                  </dl>
                </div>
              {/if}
            </section>
            <aside class="side-column">
              {#if busy}
                <section class="state-card" data-state={snapshot.activityState} role="status">
                  <p class="small-label">{t("Camera evidence","Данные камеры")}</p>
                  <p class="state-name">{stale || unknownLink ? activityName : presenceName}</p>
                  {#if snapshot.session?.stateMs}
                    <button class="text-btn" onclick={()=>go("activity")}>{t("Work time","Время работы")} · {duration(snapshot.session.stateMs[1]+snapshot.session.stateMs[2])} ↗</button>
                  {/if}
                  {#if snapshot.microphoneEnabled}
                    <p class="state-detail">{t("Microphone","Микрофон")} · {snapshot.microphoneError ? t("Unavailable","Недоступен") : snapshot.speech == null ? t("No signal","Нет сигнала") : snapshot.speech ? t("Speech","Речь") : t("Quiet","Тишина")}</p>
                  {/if}
                  {#if snapshot.phoneEnabled}
                    <p class="state-detail">NanoDet · {snapshot.phoneError ? t("Unavailable","Недоступен") : snapshot.phoneScore == null ? "—" : Math.round(snapshot.phoneScore*100)+"%"}</p>
                  {/if}
                  {#if snapshot.microphoneError || snapshot.phoneError}<details class="advanced"><summary>{t("Sensor error","Ошибка датчика")}</summary>{snapshot.microphoneError || snapshot.phoneError}</details>{/if}
                  <p class="state-detail">{t("System idle signal","Системный сигнал простоя")} · {inputName}</p>
                  {#if (snapshot.intervalMs ?? 0)>2000}<p class="state-detail">{t("Sparse samples cannot confirm continuous presence.","Редкие измерения не подтверждают непрерывное присутствие.")}</p>{/if}
                </section>
                <section class="panel">
                  <h2>{t("Live measurements","Измерения")}</h2>
                  <dl>
                    <div><dt>{t("Faces","Лиц в кадре")}</dt><dd>{unknownLink ? "—" : snapshot.faceCount ?? "—"}</dd></div>
                    <div><dt>{t("Best face score","Балл детектора")}</dt><dd>{unknownLink || snapshot.bestConfidence == null ? "—" : (snapshot.bestConfidence * 100).toFixed(1)+"%"}</dd></div>
                    <div><dt>{t("Frame age","Возраст кадра")}</dt><dd>{snapshot.observationAgeMs ?? "—"} {t("ms","мс")}</dd></div>
                    <div><dt>{t("Analyzed","Обработано")}</dt><dd>{snapshot.framesAnalyzed}</dd></div>
                    <div><dt>{t("Analysis rate","Частота анализа")}</dt><dd>{stale || unknownLink ? "—" : observedFps?.toFixed(1) ?? "—"} fps</dd></div>
                  </dl>
                </section>
              {:else}
                <section class="panel controls" aria-label={t("Session controls","Параметры сессии")}>
                  <div class="config-fields">
                    <label class="field-wide">{t("Camera","Камера")}
                      {#if manual}
                        <input type="number" min="0" max="4294967295" step="1" bind:value={cameraIndex} disabled={commandPending} />
                      {:else}
                        <select bind:value={cameraIndex} disabled={listing || commandPending}>
                          <option value={undefined}>{listing ? t("Searching…","Идёт поиск…") : cameras.length ? t("Select camera","Выберите камеру") : t("No camera found","Камера не найдена")}</option>
                          {#each cameras as [index,name]}<option value={index}>{name} · {index}</option>{/each}
                        </select>
                      {/if}
                    </label>
                  </div>
                  <div class="device-tools">
                    <button class="text-btn" onclick={devices} disabled={listing || commandPending}>{t("Refresh","Обновить")}</button>
                    <button class="text-btn" disabled={commandPending || listing} onclick={() => {manual = !manual; cameraIndex = undefined; cameraError = "";}}>{manual ? t("Use list","К списку") : t("Enter index","Ввести номер")}</button>
                  </div>
                  {#if !cameras.length && !manual && !listing}<p class="field-note">{t("Connect a camera and refresh the list.","Подключите камеру и обновите список.")}</p>{/if}
                  <div class="rate-presets" role="group" aria-label={t("Analysis rate","Частота анализа")}>
                    {#each [1000,250,0] as period,i}
                      <button type="button" class:selected={intervalMs===period} aria-pressed={intervalMs===period} onclick={() => intervalMs=period} disabled={commandPending}>{[t("1 / s","1 / с"),t("4 / s","4 / с"),t("Max","Макс.")][i]}</button>
                    {/each}
                  </div>
                  <details class="advanced">
                    <summary>{t("Analysis settings","Параметры анализа")} · {modelInputSide} px</summary>
                    <div class="config-fields">
                      <label>{t("Period (ms)","Период (мс)")}<input type="number" min="0" max="60000" step="1" bind:value={intervalMs} disabled={commandPending} /></label>
                      <label>{t("Model","Модель")}<select bind:value={modelInputSide} disabled={commandPending}>
                        {#each sizes as side}<option value={side}>{side} × {side}</option>{/each}
                      </select></label>
                    </div>
                    <p class="field-note">{t("0 removes the rate limit. Larger inputs help with small faces.","0 снимает ограничение частоты. Больший размер помогает находить мелкие лица.")}</p>
                  </details>
                  {#if !Number.isInteger(intervalMs) || intervalMs < 0 || intervalMs > 60000}<p role="alert">{t("Use 0–60000 whole milliseconds.","Укажите целое число от 0 до 60000 мс.")}</p>{/if}
                  {#if manual && (cameraIndex == null || !Number.isInteger(cameraIndex) || cameraIndex < 0 || cameraIndex > 4294967295)}<p role="alert">{t("Use a camera index from 0 to 4294967295.","Номер камеры — целое число от 0 до 4294967295.")}</p>{/if}
                  <label class="option"><input type="checkbox" bind:checked={inputEnabled} disabled={commandPending} />{t("Use system idle signal","Учитывать простой системы")}</label>
                  <p class="field-note">{t("Recent input suggests active work. No keystrokes are stored.","Недавний ввод — признак активной работы. Содержимое ввода не записывается.")}</p>
                  <label class="option"><input type="checkbox" bind:checked={readingEnabled} disabled={commandPending} />{t("Count screen-facing reading as work","Считать чтение у экрана работой")}</label>
                  <label class="option"><input type="checkbox" bind:checked={phoneEnabled} disabled={!phoneAvailable || commandPending} />{t("Nearby phone · NanoDet","Телефон рядом · NanoDet")}</label>
                  {#if !phoneAvailable}<p class="field-note">{t("NanoDet is not included in this build.","Модель NanoDet не включена в сборку.")}</p>{/if}
                  <label class="option"><input type="checkbox" bind:checked={microphoneEnabled} disabled={commandPending} />{t("Speech detection · microphone","Определять речь · микрофон")}</label>
                  <p class="field-note">{t("Enable signals before starting. Continuous speech can include other people or a recording.","Включите нужные сигналы до запуска. Микрофон может слышать других людей или запись.")}</p>
                </section>
              {/if}
            </aside>
          </div>
        {:else if activeView === "activity"}
          <ActivityInsights session={snapshot.session} samples={timeline} {ru} active={busy} exporting={exportTimeline} />
          {#if timelineFile}<p role="status">{t("Downloads","Загрузки")} · {timelineFile}</p>{/if}
        {:else if activeView === "profile"}
          <!-- ————— Profiler ————— -->
          <div class="profile-grid">
            <section class="panel latencies" style="--i: 0;" aria-label={t("Pipeline latency","Задержки")}>
              <div class="stage-head">
                <div>
                  <h1>{t("Pipeline latency","Задержки")}</h1>
                  <p class="stage-sub">{t("The latest analyzer pass, stage by stage.","Последний анализ по этапам.")}</p>
                </div>
                <p class="figure-line">
                  <span class="figure-big">{fmt(snapshot.lastAnalysisMs)}</span>
                  <span class="unit">{t("ms / analyzed frame","мс / кадр")}</span>
                </p>
              </div>

              {#if !snapshot.framesAnalyzed}
                <p class="stage-sub">{t("Start monitoring to measure latency.","Начните наблюдение для измерения задержек.")}</p>
              {:else}
              <div class="stage-list">
                {#each stages as stage (stage.label)}
                  <div class="stage-row">
                    <div class="stage-title">
                      <span>{stage.label}</span>
                      <strong>{fmt(stage.ms)}&nbsp;{t("ms","мс")}</strong>
                    </div>
                    <div class="track">
                      <div
                        class="fill"
                        style={`transform: scaleX(${totalStages ? Math.max(0, (stage.ms ?? 0) / totalStages) : 0});`}
                      ></div>
                    </div>
                  </div>
                {/each}
              </div>

              <div class="measure-grid">
                <div class="measure">
                  <p class="small-label">{t("Observed sample period","Фактический период")}</p>
                  <p class="measure-value">{fmt(snapshot.lastObservationPeriodMs)}<span class="unit">&nbsp;{t("ms","мс")}</span></p>
                </div>
                <div class="measure">
                  <p class="small-label">{t("Camera acquisition, parallel","Захват камеры")}</p>
                  <p class="measure-value">{fmt(snapshot.lastCaptureMs)}<span class="unit">&nbsp;{t("ms","мс")}</span></p>
                </div>
                <div class="measure">
                  <p class="small-label">{t("MJPEG decode, parallel","Декодирование")}</p>
                  <p class="measure-value">{fmt(snapshot.lastDecodeMs)}<span class="unit">&nbsp;{t("ms","мс")}</span></p>
                </div>
                <div class="measure">
                  <p class="small-label">{t("Async preview JPEG encode","Сжатие превью")}</p>
                  <p class="measure-value">{fmt(snapshot.lastPreviewMs)}<span class="unit">&nbsp;{t("ms","мс")}</span></p>
                </div>
                <div class="measure measure-wide">
                  <p class="small-label">{t("Last observation","Последний кадр")}</p>
                  <p class="measure-value measure-time">{snapshot.lastObservedAtMs ? new Date(snapshot.lastObservedAtMs).toLocaleTimeString() : "—"}</p>
                </div>
                <div class="measure measure-wide">
                  <p class="small-label">{t("Single-worker max throughput estimate","Оценка предельной скорости анализа")}</p>
                  <p class="measure-value">{unthrottledEstimate == null ? "—" : unthrottledEstimate.toFixed(2)}<span class="unit">{unthrottledEstimate == null ? "" : "\u00A0fps"}</span></p>
                </div>
              </div>

              <p class="footnote">{t("Capture and decode run in parallel. The rate estimate uses one pass and can vary.","Захват и декодирование выполняются параллельно. Оценка скорости основана на одном измерении.")}</p>
              {/if}
            </section>

            <aside class="side-column" style="--i: 1;">
              <section class="panel model-panel">
                <h2>{busy ? t("This session","Текущая сессия") : t("Last session","Последняя сессия")}</h2>
                <p class="measure-value">YuNet · {snapshot.modelInputSide ?? modelInputSide} px</p>
                <p class="state-detail">Tract ONNX · Kernix 0.14</p>
                <details class="advanced">
                  <summary>{t("How to read these numbers","Что означают показатели")}</summary>
                  <p class="field-note">{t("The median is a typical analysis time. 95% of samples finish within p95. Skipped frames are replaced by newer frames to limit latency.","Медиана показывает типичное время анализа. 95% измерений укладываются в p95. Старые кадры заменяются новыми, чтобы не копить задержку.")}</p>
                </details>
                {#if snapshot.session && snapshot.framesAnalyzed}
                  {@const metrics = snapshot.session}
                  <dl>
                    <div><dt>{t("Analyzed frames","Обработано кадров")}</dt><dd>{snapshot.framesAnalyzed}</dd></div>
                    <div><dt>{t("Analysis rate","Частота анализа")}</dt><dd>{observedFps?.toFixed(1) ?? "—"} fps</dd></div>
                    <div><dt>{t("Skipped frames","Пропущено кадров")}</dt><dd>{metrics.skippedFrames}</dd></div>
                    <div><dt>{t("Preview drops","Пропуски превью")}</dt><dd>{metrics.droppedPreviews}</dd></div>
                  </dl>
                  <h2>{t("Last 30 seconds","За последние 30 с")}</h2>
                  <dl>
                    <div><dt>{t("Samples","Измерений")}</dt><dd>{metrics.samples}</dd></div>
                    <div><dt>{t("Median","Медиана")}</dt><dd>{fmt(metrics.medianMs)} {t("ms","мс")}</dd></div>
                    <div><dt>p95</dt><dd>{fmt(metrics.p95Ms)} {t("ms","мс")}</dd></div>
                  </dl>
                {/if}
              </section>
            </aside>
          </div>
        {:else}
          <!-- ————— Settings ————— -->
          <div class="settings-grid">
            <section class="panel settings-panel" style="--i: 0;" aria-label={t("Appearance settings","Настройки оформления")}>
              <div class="stage-head">
                <div>
                  <h1>{t("Appearance","Оформление")}</h1>
                  <p class="stage-sub">{t("Everything is personal and stays on this device.","Настройки хранятся на устройстве.")}</p>
                </div>
              </div>

              <label class="option">Language / Язык
                <select value={ru?"ru":"en"} onchange={(e) => ru=e.currentTarget.value==="ru"}>
                  <option value="ru">Русский</option><option value="en">English</option>
                </select>
              </label>
              <div class="setting-group" role="group" aria-label={t("Theme","Тема")}>
                <p class="small-label">{t("Theme","Тема")}</p>
                <div class="theme-row">
                  {#each themes as theme (theme.id)}
                    <button
                      type="button"
                      class="theme-card"
                      class:selected={appearance.theme === theme.id}
                      data-theme-preview={theme.id}
                      aria-pressed={appearance.theme === theme.id}
                      onclick={() => appearance.theme = theme.id as ThemeId}
                    >
                      <span class="theme-swatch" aria-hidden="true">
                        <span class="swatch-paper"></span>
                        <span class="swatch-ink"></span>
                        <span class="swatch-accent"></span>
                      </span>
                      <span class="theme-name">{theme.name}</span>
                      <span class="theme-hint">{t(theme.hint, {paper:"Светлая",bone:"Тёплая",graphite:"Графит",night:"Тёмно-синяя"}[theme.id])}</span>
                    </button>
                  {/each}
                </div>
              </div>

              <div class="setting-group" role="group" aria-label={t("Accent color","Цвет акцента")}>
                <p class="small-label">{t("Accent","Акцент")}</p>
                <div class="accent-row">
                  {#each accents as accent (accent.id)}
                    <button
                      type="button"
                      class="accent-swatch"
                      class:selected={appearance.accent === accent.id}
                      data-accent-preview={accent.id}
                      aria-pressed={appearance.accent === accent.id}
                      aria-label={`Accent ${accent.name}`}
                      title={accent.name}
                      onclick={() => appearance.accent = accent.id as AccentId}
                    ></button>
                  {/each}
                  <span class="accent-note" aria-hidden="true"></span>
                </div>
              </div>

              <div class="setting-pair">
                <div class="setting-group" role="group" aria-label={t("Density","Плотность")}>
                  <p class="small-label">{t("Density","Плотность")}</p>
                  <div class="segmented">
                    <button type="button" aria-pressed={appearance.density === "cozy"} class:selected={appearance.density === "cozy"} onclick={() => appearance.density = "cozy" as DensityId}>{t("Cozy","Свободно")}</button>
                    <button type="button" aria-pressed={appearance.density === "compact"} class:selected={appearance.density === "compact"} onclick={() => appearance.density = "compact" as DensityId}>{t("Compact","Компактно")}</button>
                  </div>
                </div>

                <div class="setting-group" role="group" aria-label={t("Motion","Анимация")}>
                  <p class="small-label">{t("Motion","Анимация")}</p>
                  <div class="segmented">
                    <button type="button" aria-pressed={appearance.motion === "full"} class:selected={appearance.motion === "full"} onclick={() => appearance.motion = "full" as MotionId}>{t("Full","Полная")}</button>
                    <button type="button" aria-pressed={appearance.motion === "brisk"} class:selected={appearance.motion === "brisk"} onclick={() => appearance.motion = "brisk" as MotionId}>{t("Brisk","Быстрая")}</button>
                    <button type="button" aria-pressed={appearance.motion === "still"} class:selected={appearance.motion === "still"} onclick={() => appearance.motion = "still" as MotionId}>{t("Still","Выкл.")}</button>
                  </div>
                </div>
              </div>

              <div class="setting-group">
                <label class="small-label" for="text-scale">{t("Text scale","Масштаб текста")}</label>
                <div class="scale-row">
                  <input id="text-scale" type="range" min="90" max="200" step="5" bind:value={appearance.textScale} onchange={(e) => appearance.textScale = clampTextScale(Number(e.currentTarget.value))} />
                  <output for="text-scale">{appearance.textScale}%</output>
                </div>
              </div>

              <div class="settings-actions">
                <button type="button" class="quiet-action" onclick={resetAppearance}>{t("Reset appearance","Сбросить оформление")}</button>
              </div>
            </section>

            <section class="panel privacy-panel" style="--i: 1;" aria-label={t("Privacy principles","Приватность")}>
              <h2>{t("Privacy","Приватность")}</h2>
              <p class="stage-sub">{t("Camera analysis is local. No video, audio or keystrokes are stored. Technical logs can include device information.","Анализ выполняется на устройстве. Видео, звук и нажатия клавиш не сохраняются. Журнал диагностики может содержать сведения об устройстве.")}</p>
              <label class="option"><input type="checkbox" bind:checked={inputEnabled} disabled={busy || commandPending}/>{t("Use system idle signal","Учитывать простой системы")}</label>
              <p class="field-note">{inputName} · {t("Idle time only. A visible face does not prove attention.","Только длительность простоя. Наличие лица не подтверждает внимательность.")}</p>
              <label class="option"><input type="checkbox" checked={tray} disabled={trayPending} onchange={toggleTray}/>{t("Show tray controls","Управление из трея")}</label>
              <p class="field-note">{t("Minimize to continue. Closing stops the camera.","Сверните окно для работы в фоне. Закрытие отключает камеру.")}</p>
              <h2>{t("Local history","История на устройстве")}</h2>
              <label class="option"><input type="checkbox" checked={history.enabled} onchange={(e) => {
                if (e.currentTarget.checked) { history.enabled=true; saveHistory(); }
                else confirmClear=true;
                e.currentTarget.checked=history.enabled;
              }}/>{t("Save summaries from the next session","Сохранять итоги со следующей сессии")}</label>
              <p class="field-note">{t("Up to 100 summaries, cleared after 30 days on launch. Turning this off deletes saved summaries.","До 100 сводок. При запуске данные старше 30 дней удаляются. Отключение удаляет сохранённые сводки.")}</p>
              {#if confirmClear}
                <p>{t("Disable and delete all summaries?","Отключить и удалить все сводки?")}</p>
                <button class="quiet-action" onclick={() => {history={enabled:false,rows:[]};rememberSession=false;saveHistory();confirmClear=false;}}>{t("Delete all","Удалить всё")}</button>
                <button class="text-btn" onclick={() => confirmClear=false}>{t("Cancel","Отмена")}</button>
              {/if}
              {#if history.rows.length}
                <button class="quiet-action" onclick={exportHistory}>{t("Export CSV","Скачать CSV")}</button>
                {#if exported}<p role="status">{t("Downloads","Загрузки")} · {exported}</p>{/if}
                {#each history.rows as row,i}
                  <details class="advanced">
                    <summary>{new Date(row.ended).toLocaleString(ru ? "ru" : "en")} · {duration(row.elapsedMs)}</summary>
                    <p>{t("One face","Одно лицо")} · {duration(row.oneMs)}<br/>{t("Several","Несколько")} · {duration(row.multipleMs)}<br/>{t("No face","Нет лица")} · {duration(row.absentMs)}<br/>{t("Unknown","Нет данных")} · {duration(row.unknownMs)}</p>
                    {#if row.stateMs}<dl>{#each STATES as key,index}<div><dt>{label(key,ru)}</dt><dd>{duration(row.stateMs[index])}</dd></div>{/each}</dl>{/if}
                    <button class="text-btn" onclick={() => {history.rows.splice(i,1);saveHistory();}}>{t("Delete summary","Удалить сводку")}</button>
                  </details>
                {/each}
              {/if}
              {#if storageWarning}<p role="alert">{t("Storage unavailable. Changes may not persist.","Хранилище недоступно. Изменения могут не сохраниться.")}</p>{/if}
            </section>
          </div>
        {/if}
      </div>
    {/key}
  </main>

  {#if details}
    <details class="error-panel">
      <summary><span role="alert">{explain(details)}</span> · {t("Details","Подробности")}</summary>
      <p>{details}</p>
      <button class="quiet-action" onclick={() => {commandError = previewError = ""; void refresh(); if (!busy) {go("observe"); void devices();}}}>{t("Refresh","Обновить")}</button>
    </details>
  {/if}
  <footer class="app-footer">
    <div class="session-label" role="status">
      <strong>{phaseName}</strong>
      <span>{busy ? (previewEnabled ? t("Preview on","Просмотр включён") : t("Preview hidden","Изображение скрыто")) :
        cameraIndex == null ? t("Choose a camera","Выберите камеру") : t("Camera","Камера") + " " + cameraIndex}</span>
    </div>
    {#if snapshot.session && busy}<time>{duration(snapshot.session.elapsedMs)}</time>{/if}
    {#if snapshot.phase === "running" && !unknownLink && !stopping}
      <button class="text-btn pause" title={t("Ends this segment and releases the camera","Завершить отрезок и освободить камеру")} onclick={() => {paused = true; void stop();}}>{t("Pause","Пауза")}</button>
    {/if}
    {#if busy || commandPending || unknownLink || stopping}
      <button class="primary-action stop" onclick={stop} disabled={stopping || snapshot.phase === "stopping"}>
        {stopping || snapshot.phase === "stopping" ? t("Stopping…","Остановка…") : t("Stop","Остановить")}
      </button>
    {:else if !canStart && activeView !== "observe"}
      <button class="primary-action" onclick={() => go("observe")}>{t("Set up","Настроить")}</button>
    {:else}
      <button class="primary-action" onclick={start} disabled={!canStart}>
        {paused ? t("Resume","Продолжить") : snapshot.phase === "error" ? t("Retry","Повторить") : t("Start monitoring","Начать наблюдение")}
      </button>
    {/if}
    <a class="kiyoro-link" href="https://kiyo.ro" target="_blank" rel="noopener noreferrer" onclick={openKiyoro} aria-label={t("Developed by the Kiyoro team · kiyo.ro","Разработано командой Kiyoro · kiyo.ro")}>
      <span>{t("Developed by the","Разработано командой")} <b>{t("Kiyoro team","Kiyoro")}</b></span>
      <img class="kiyoro" src={logo} width="28" height="29" alt="" />
    </a>
  </footer>
</div>
