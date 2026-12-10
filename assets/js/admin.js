const adminStatus = document.querySelector("#admin-status");
const adminDashboard = document.querySelector("#admin-dashboard");
const copyFields = document.querySelector("#copy-fields");
const copyTabs = document.querySelector("#copy-tabs");
const adminSectionTabs = document.querySelector("#admin-section-tabs");
const copyForm = document.querySelector("#copy-form");
const twitchSearchForm = document.querySelector("#twitch-search-form");
const twitchCategory = document.querySelector("#twitch-category");
const twitchTitleTerms = document.querySelector("#twitch-title-terms");
const twitchTagTerms = document.querySelector("#twitch-tag-terms");
const twitchSearchSubmit = document.querySelector("#twitch-search-submit");
const streamerForm = document.querySelector("#streamer-form");
const streamerLogin = document.querySelector("#streamer-login");
const streamerDisplayName = document.querySelector("#streamer-display-name");
const streamerTagline = document.querySelector("#streamer-tagline");
const streamerSubmit = document.querySelector("#streamer-submit");
const streamerCancel = document.querySelector("#streamer-cancel");
const streamersList = document.querySelector("#streamers-list");
const serverForm = document.querySelector("#server-form");
const serverName = document.querySelector("#server-name");
const serverUrl = document.querySelector("#server-url");
const serverSave = document.querySelector("#server-save");
const serverHistoryCount = document.querySelector("#admin-server-history-count");
const serverHistoryReset = document.querySelector("#server-history-reset");
let editingStreamerId = null;
let adminServerState = null;

const COPY_SECTIONS = [
  { id: "general", label: "General", matches: (key) => /^(site|announcement|nav)\./.test(key) },
  { id: "inicio", label: "Inicio", matches: (key) => /^(hero|ticker)\./.test(key) },
  { id: "clan", label: "Clan y actividades", matches: (key) => /^(clan|activities|activity)\./.test(key) },
  { id: "members", label: "Miembros", matches: (key) => key.startsWith("members.") },
  { id: "twitch", label: "Twitch", matches: (key) => /^(official_streamers|streamers)\./.test(key) },
  { id: "recruitment", label: "Reclutamiento", matches: (key) => key.startsWith("recruitment.") },
  { id: "footer", label: "Footer", matches: (key) => key.startsWith("footer.") }
];

const themeToggle = document.querySelector(".theme-toggle");
const themeLabel = document.querySelector(".theme-label");
const themeIcon = themeToggle.querySelector("[aria-hidden='true']");
const themeColor = document.querySelector('meta[name="theme-color"]');

function setTheme(theme) {
  const isDark = theme === "dark";
  document.documentElement.dataset.theme = theme;
  themeToggle.setAttribute("aria-pressed", String(isDark));
  themeToggle.setAttribute("aria-label", isDark ? "Activar modo claro" : "Activar modo oscuro");
  themeLabel.textContent = isDark ? "Modo claro" : "Modo oscuro";
  themeIcon.textContent = isDark ? "☀" : "☾";
  themeColor.content = isDark ? "#17131d" : "#eee4d1";
}

let savedTheme;
try {
  savedTheme = localStorage.getItem("lineage-clan-theme");
} catch (error) {
  console.warn("No se pudo leer la preferencia de tema guardada.", error);
}
setTheme(savedTheme === "light" ? "light" : "dark");

themeToggle.addEventListener("click", () => {
  const nextTheme = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
  setTheme(nextTheme);
  try {
    localStorage.setItem("lineage-clan-theme", nextTheme);
  } catch (error) {
    console.warn("No se pudo guardar la preferencia de tema.", error);
  }
});

async function requestJson(url, options = {}) {
  const response = await fetch(url, {
    headers: { Accept: "application/json", ...(options.body ? { "Content-Type": "application/json" } : {}) },
    cache: "no-store",
    ...options
  });
  if (!response.ok) {
    let message = `La solicitud respondió ${response.status}.`;
    try {
      const error = await response.json();
      if (typeof error.error === "string") {
        message = error.error;
      }
    } catch (parseError) {
      console.warn("La respuesta de error no era JSON.", parseError);
    }
    throw new Error(message);
  }
  if (response.status === 204) {
    return null;
  }
  return response.json();
}

function createCopyField(field) {
  const wrapper = document.createElement("label");
  wrapper.className = "copy-field";
  const name = document.createElement("span");
  name.className = "copy-field-label";
  name.textContent = field.label;
  const control = document.createElement(field.multiline ? "textarea" : "input");
  control.name = field.key;
  control.value = field.value;
  control.maxLength = 2000;
  control.dataset.copyKey = field.key;
  if (field.multiline) {
    control.rows = 3;
  } else {
    control.type = "text";
  }
  wrapper.append(name, control);
  return wrapper;
}

function activateAdminSection(section) {
  adminSectionTabs.querySelectorAll("[data-admin-tab]").forEach((tab) => {
    const active = tab.dataset.adminTab === section;
    tab.setAttribute("aria-selected", String(active));
    tab.tabIndex = active ? 0 : -1;
    tab.classList.toggle("is-active", active);
  });
  adminDashboard.querySelectorAll("[data-admin-panel]").forEach((panel) => {
    panel.hidden = panel.dataset.adminPanel !== section;
  });
}

function activateCopySection(section) {
  copyTabs.querySelectorAll("[data-copy-tab]").forEach((tab) => {
    const active = tab.dataset.copyTab === section;
    tab.setAttribute("aria-selected", String(active));
    tab.tabIndex = active ? 0 : -1;
    tab.classList.toggle("is-active", active);
  });
  copyFields.querySelectorAll("[data-copy-panel]").forEach((panel) => {
    panel.hidden = panel.dataset.copyPanel !== section;
  });
}

function bindTabList(tablist, selector, dataKey, activate) {
  tablist.addEventListener("click", (event) => {
    if (!(event.target instanceof Element)) {
      return;
    }
    const tab = event.target.closest(selector);
    if (tab) {
      activate(tab.dataset[dataKey]);
    }
  });

  tablist.addEventListener("keydown", (event) => {
    const tabs = [...tablist.querySelectorAll(selector)];
    const currentIndex = tabs.indexOf(document.activeElement);
    if (currentIndex < 0 || !["ArrowRight", "ArrowLeft", "Home", "End"].includes(event.key)) {
      return;
    }
    event.preventDefault();
    const nextIndex = event.key === "Home"
      ? 0
      : event.key === "End"
        ? tabs.length - 1
        : (currentIndex + (event.key === "ArrowRight" ? 1 : tabs.length - 1)) % tabs.length;
    const nextTab = tabs[nextIndex];
    activate(nextTab.dataset[dataKey]);
    nextTab.focus();
  });
}

function renderCopyFields(fields) {
  copyTabs.replaceChildren();
  copyFields.replaceChildren();

  COPY_SECTIONS.forEach((section) => {
    const sectionFields = fields.filter((field) => section.matches(field.key));
    if (sectionFields.length === 0) {
      return;
    }
    const tabId = `copy-tab-${section.id}`;
    const panelId = `copy-panel-${section.id}`;
    const tab = document.createElement("button");
    tab.className = "copy-tab";
    tab.type = "button";
    tab.id = tabId;
    tab.role = "tab";
    tab.dataset.copyTab = section.id;
    tab.setAttribute("aria-controls", panelId);
    tab.setAttribute("aria-selected", "false");
    tab.tabIndex = -1;
    tab.textContent = section.label;

    const panel = document.createElement("div");
    panel.className = "copy-tab-panel";
    panel.id = panelId;
    panel.role = "tabpanel";
    panel.dataset.copyPanel = section.id;
    panel.setAttribute("aria-labelledby", tabId);
    panel.tabIndex = 0;
    panel.hidden = true;
    const grid = document.createElement("div");
    grid.className = "copy-fields";
    grid.append(...sectionFields.map(createCopyField));
    panel.append(grid);
    copyTabs.append(tab);
    copyFields.append(panel);
  });
  activateCopySection("general");
}

bindTabList(adminSectionTabs, "[data-admin-tab]", "adminTab", activateAdminSection);
bindTabList(copyTabs, "[data-copy-tab]", "copyTab", activateCopySection);

function renderAdminStreamers(streamers) {
  streamersList.replaceChildren();
  if (streamers.length === 0) {
    const empty = document.createElement("p");
    empty.className = "admin-empty";
    empty.textContent = "Todavía no hay streamers agregados.";
    streamersList.append(empty);
    return;
  }

  streamers.forEach((streamer) => {
    const row = document.createElement("article");
    row.className = "admin-streamer-row";
    const details = document.createElement("div");
    const name = document.createElement("strong");
    name.textContent = streamer.display_name;
    const login = document.createElement("span");
    login.textContent = `twitch.tv/${streamer.login}`;
    const tagline = document.createElement("p");
    tagline.textContent = streamer.tagline || "Sin descripción";
    details.append(name, login, tagline);

    const actions = document.createElement("div");
    actions.className = "admin-streamer-actions";
    const edit = document.createElement("button");
    edit.className = "admin-secondary-button";
    edit.type = "button";
    edit.textContent = "Editar";
    edit.addEventListener("click", () => beginEdit(streamer));
    const remove = document.createElement("button");
    remove.className = "admin-danger-button";
    remove.type = "button";
    remove.textContent = "Eliminar";
    remove.addEventListener("click", () => deleteStreamer(streamer));
    actions.append(edit, remove);
    row.append(details, actions);
    streamersList.append(row);
  });
}

function renderAdminServerState(state) {
  adminServerState = state;
  serverName.value = state.current?.name || "";
  serverUrl.value = state.current?.url || "";
  serverHistoryCount.textContent = state.history_count === 1
    ? "1 servidor anterior guardado."
    : `${state.history_count} servidores anteriores guardados.`;
  serverHistoryReset.disabled = state.history_count === 0;
}

async function loadAdminServerState() {
  const state = await requestJson("/api/admin/server");
  if (
    !state ||
    (state.current !== null &&
      (!state.current || typeof state.current.name !== "string" || typeof state.current.url !== "string")) ||
    !Number.isInteger(state.history_count) ||
    state.history_count < 0
  ) {
    throw new Error("La respuesta de configuración del servidor no es válida.");
  }
  renderAdminServerState(state);
}

async function loadStreamers() {
  const streamers = await requestJson("/api/admin/streamers");
  if (!Array.isArray(streamers)) {
    throw new Error("La respuesta de streamers no es válida.");
  }
  renderAdminStreamers(streamers);
}

function beginEdit(streamer) {
  editingStreamerId = streamer.id;
  streamerLogin.value = streamer.login;
  streamerDisplayName.value = streamer.display_name;
  streamerTagline.value = streamer.tagline;
  streamerSubmit.firstChild.textContent = "Guardar cambios ";
  streamerCancel.hidden = false;
  streamerLogin.focus();
}

function resetStreamerForm() {
  editingStreamerId = null;
  streamerForm.reset();
  streamerSubmit.firstChild.textContent = "Agregar streamer ";
  streamerCancel.hidden = true;
}

streamerCancel.addEventListener("click", resetStreamerForm);

async function deleteStreamer(streamer) {
  if (!window.confirm(`¿Eliminar a ${streamer.display_name} de los streamers oficiales?`)) {
    return;
  }
  try {
    await requestJson(`/api/admin/streamers/${encodeURIComponent(streamer.id)}`, { method: "DELETE" });
    await loadStreamers();
    adminStatus.textContent = `${streamer.display_name} fue eliminado.`;
  } catch (error) {
    adminStatus.textContent = error.message;
  }
}

copyForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const inputs = [...copyFields.querySelectorAll("[data-copy-key]")];
  const submitButton = copyForm.querySelector('button[type="submit"]');
  submitButton.disabled = true;
  adminStatus.textContent = "Guardando textos…";
  try {
    for (const input of inputs) {
      await requestJson(`/api/admin/content/${encodeURIComponent(input.dataset.copyKey)}`, {
        method: "PUT",
        body: JSON.stringify({ value: input.value })
      });
    }
    adminStatus.textContent = "Textos guardados. La landing mostrará los cambios en su próxima carga.";
  } catch (error) {
    adminStatus.textContent = `No se pudieron guardar todos los textos: ${error.message}`;
  } finally {
    submitButton.disabled = false;
  }
});

twitchSearchForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  twitchSearchSubmit.disabled = true;
  adminStatus.textContent = "Guardando filtros de Twitch…";
  try {
    await requestJson("/api/admin/twitch-search", {
      method: "PUT",
      body: JSON.stringify({
        category: twitchCategory.value,
        title_terms: twitchTitleTerms.value,
        tag_terms: twitchTagTerms.value
      })
    });
    adminStatus.textContent = "Filtros guardados. La búsqueda se actualizará en la siguiente consulta.";
  } catch (error) {
    adminStatus.textContent = error.message;
  } finally {
    twitchSearchSubmit.disabled = false;
  }
});

serverForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (!serverForm.reportValidity()) {
    return;
  }
  serverSave.disabled = true;
  adminStatus.textContent = "Guardando servidor actual…";
  try {
    await requestJson("/api/admin/server", {
      method: "PUT",
      body: JSON.stringify({ name: serverName.value, url: serverUrl.value })
    });
    await loadAdminServerState();
    adminStatus.textContent = "Servidor actual guardado. El anterior se archiva cuando cambia el nombre.";
  } catch (error) {
    adminStatus.textContent = error.message;
  } finally {
    serverSave.disabled = false;
  }
});

serverHistoryReset.addEventListener("click", async () => {
  if (!window.confirm("¿Reiniciar el historial? Se eliminarán los servidores anteriores; el servidor actual se conservará.")) {
    return;
  }
  serverHistoryReset.disabled = true;
  adminStatus.textContent = "Reiniciando historial de servidores…";
  try {
    await requestJson("/api/admin/server-history", { method: "DELETE" });
    await loadAdminServerState();
    adminStatus.textContent = "Historial de servidores reiniciado.";
  } catch (error) {
    adminStatus.textContent = error.message;
    serverHistoryReset.disabled = adminServerState?.history_count === 0;
  }
});

streamerForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (!streamerForm.reportValidity()) {
    return;
  }
  streamerSubmit.disabled = true;
  const data = {
    login: streamerLogin.value,
    display_name: streamerDisplayName.value,
    tagline: streamerTagline.value
  };
  try {
    if (editingStreamerId === null) {
      await requestJson("/api/admin/streamers", {
        method: "POST",
        body: JSON.stringify(data)
      });
      adminStatus.textContent = `${data.display_name} fue agregado.`;
    } else {
      await requestJson(`/api/admin/streamers/${encodeURIComponent(editingStreamerId)}`, {
        method: "PUT",
        body: JSON.stringify(data)
      });
      adminStatus.textContent = `${data.display_name} fue actualizado.`;
    }
    resetStreamerForm();
    await loadStreamers();
  } catch (error) {
    adminStatus.textContent = error.message;
  } finally {
    streamerSubmit.disabled = false;
  }
});

async function initializeAdmin() {
  try {
    const [contentResponse, searchSettingsResponse, streamersResponse, serverResponse] = await Promise.all([
      fetch("/api/admin/content", { headers: { Accept: "application/json" }, cache: "no-store" }),
      fetch("/api/admin/twitch-search", { headers: { Accept: "application/json" }, cache: "no-store" }),
      fetch("/api/admin/streamers", { headers: { Accept: "application/json" }, cache: "no-store" }),
      fetch("/api/admin/server", { headers: { Accept: "application/json" }, cache: "no-store" })
    ]);
    if (contentResponse.status === 401 || contentResponse.status === 403) {
      adminStatus.textContent = "Tu sesión no tiene permiso para administrar este sitio.";
      return;
    }
    if (!contentResponse.ok || !searchSettingsResponse.ok || !streamersResponse.ok || !serverResponse.ok) {
      throw new Error("No se pudieron cargar los datos del panel. Revisa la sesión y la configuración admin.");
    }
    const [fields, searchSettings, streamers, serverState] = await Promise.all([
      contentResponse.json(),
      searchSettingsResponse.json(),
      streamersResponse.json(),
      serverResponse.json()
    ]);
    if (!Array.isArray(fields) || !Array.isArray(streamers) || !searchSettings || !serverState) {
      throw new Error("La respuesta del servidor no tiene el formato esperado.");
    }
    renderCopyFields(fields);
    twitchCategory.value = searchSettings.category;
    twitchTitleTerms.value = searchSettings.title_terms.join(", ");
    twitchTagTerms.value = searchSettings.tag_terms.join(", ");
    renderAdminStreamers(streamers);
    renderAdminServerState(serverState);
    activateAdminSection("content");
    adminDashboard.hidden = false;
    adminStatus.textContent = "Sesión admin activa.";
  } catch (error) {
    adminStatus.textContent = error.message;
    console.error("No se pudo iniciar el panel admin:", error);
  }
}

initializeAdmin();
