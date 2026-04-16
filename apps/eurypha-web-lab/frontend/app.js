const tauriCore = window.__TAURI__?.core;

const elements = {
  reportShell: document.getElementById("report-shell"),
  reportOrigin: document.getElementById("report-origin"),
  editorStatus: document.getElementById("editor-status"),
  textarea: document.getElementById("trial-log"),
  loadPositive: document.getElementById("load-positive"),
  loadQc: document.getElementById("load-qc"),
  analyze: document.getElementById("analyze"),
};

const STATUS_COPY = {
  ok: "Calibrated result path",
  indeterminate: "QC escalation required",
};

function escapeHtml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll("\"", "&quot;")
    .replaceAll("'", "&#39;");
}

function formatDiopters(value) {
  return typeof value === "number" ? `${value.toFixed(2)} D` : "n/a";
}

function formatInterval(interval) {
  if (!Array.isArray(interval) || interval.length !== 2) {
    return "n/a";
  }

  return `[${interval[0].toFixed(2)}, ${interval[1].toFixed(2)}] D`;
}

function reportNarrative(report) {
  if (report.status === "ok") {
    return "This dataset stays on the healthy-path branch: the posterior is narrow enough to keep the estimate live.";
  }

  const flags = Array.isArray(report.qualityFlags) ? report.qualityFlags : report.quality_flags;
  if (Array.isArray(flags) && flags.includes("wide_credible_interval")) {
    return "The solver converges, but the uncertainty stays too wide for a desktop MVP to present as a clean pass.";
  }

  return "The current trial log falls back to QC-first behavior and should be reviewed before any stronger interpretation.";
}

function reportFlags(report) {
  const flags = Array.isArray(report.qualityFlags) ? report.qualityFlags : report.quality_flags;
  if (!Array.isArray(flags) || flags.length === 0) {
    return "<li>none</li>";
  }

  return flags
    .map((flag) => `<li>${escapeHtml(flag.replaceAll("_", " "))}</li>`)
    .join("");
}

function renderReport(report, originLabel) {
  const status = report.status ?? "indeterminate";
  const statusClass = status === "ok" ? "chip chip--ok" : "chip chip--warn";
  const entropy = typeof report.posterior_entropy === "number"
    ? `${report.posterior_entropy.toFixed(3)} bits`
    : "n/a";

  elements.reportOrigin.textContent = originLabel;
  elements.reportShell.innerHTML = `
    <div class="report-head">
      <div>
        <span class="${statusClass}">${escapeHtml(status)}</span>
        <p class="report-head__copy">${escapeHtml(STATUS_COPY[status] ?? "Assessment state")}</p>
      </div>
      <p class="report-head__narrative">${escapeHtml(reportNarrative(report))}</p>
    </div>
    <div class="metric-grid">
      <article class="metric-card">
        <span class="metric-card__label">MAP</span>
        <strong>${escapeHtml(formatDiopters(report.estimate_map_diopters))}</strong>
      </article>
      <article class="metric-card">
        <span class="metric-card__label">Mean</span>
        <strong>${escapeHtml(formatDiopters(report.estimate_mean_diopters))}</strong>
      </article>
      <article class="metric-card">
        <span class="metric-card__label">95% CI</span>
        <strong>${escapeHtml(formatInterval(report.credible_interval_95_diopters))}</strong>
      </article>
      <article class="metric-card">
        <span class="metric-card__label">Entropy</span>
        <strong>${escapeHtml(entropy)}</strong>
      </article>
    </div>
    <div class="detail-grid">
      <article class="detail-card">
        <h3>Quality flags</h3>
        <ul>${reportFlags(report)}</ul>
      </article>
      <article class="detail-card">
        <h3>Sensor uncertainty</h3>
        <p>${escapeHtml(report.sensor_uncertainty_summary ?? "n/a")}</p>
      </article>
      <article class="detail-card detail-card--full">
        <h3>Model hash</h3>
        <p>${escapeHtml(report.model_version_hash ?? "n/a")}</p>
      </article>
    </div>
  `;
}

function renderError(error) {
  elements.reportOrigin.textContent = "Backend error";
  elements.reportShell.innerHTML = `
    <article class="detail-card detail-card--error">
      <h3>Request failed</h3>
      <p>${escapeHtml(error)}</p>
    </article>
  `;
}

async function invoke(command, args = {}) {
  if (!tauriCore?.invoke) {
    throw new Error("Tauri runtime not available. Launch this UI through `cargo run -p eurypha-web-lab`.");
  }

  return tauriCore.invoke(command, args);
}

function setBusy(isBusy, label) {
  elements.editorStatus.textContent = isBusy ? label : "Ready";
  elements.analyze.disabled = isBusy;
  elements.loadPositive.disabled = isBusy;
  elements.loadQc.disabled = isBusy;
}

async function loadDemo(mode) {
  const trialCommand = mode === "positive" ? "positive_demo_trial_log_json" : "qc_demo_trial_log_json";
  const reportCommand = mode === "positive" ? "positive_demo_report" : "qc_demo_report";
  const origin = mode === "positive" ? "Positive fixture" : "QC fixture";

  setBusy(true, `Loading ${origin}`);
  try {
    const [trialLogJson, report] = await Promise.all([
      invoke(trialCommand),
      invoke(reportCommand),
    ]);
    elements.textarea.value = trialLogJson;
    renderReport(report, origin);
  } catch (error) {
    renderError(error);
  } finally {
    setBusy(false, "Ready");
  }
}

async function analyzeEditor() {
  setBusy(true, "Analyzing trial log");
  try {
    const report = await invoke("analyze_trial_log_json", {
      trialLogJson: elements.textarea.value,
    });
    renderReport(report, "Custom analysis");
  } catch (error) {
    renderError(error);
  } finally {
    setBusy(false, "Ready");
  }
}

async function boot() {
  elements.loadPositive.addEventListener("click", () => {
    loadDemo("positive");
  });
  elements.loadQc.addEventListener("click", () => {
    loadDemo("qc");
  });
  elements.analyze.addEventListener("click", () => {
    analyzeEditor();
  });
  await loadDemo("positive");
  document.body.classList.add("is-ready");
}

boot().catch((error) => {
  renderError(error instanceof Error ? error.message : String(error));
});
