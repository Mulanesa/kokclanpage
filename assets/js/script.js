const root = document.documentElement;
const themeToggle = document.querySelector(".theme-toggle");
const themeLabel = document.querySelector(".theme-label");
const themeIcon = themeToggle.querySelector("[aria-hidden='true']");
const themeColor = document.querySelector('meta[name="theme-color"]');
let siteCopy = {};
let publicServerState = null;
let discordMembersData = null;
let discordMembersError = null;
let discordMembersRefreshInterval;
let selectedMemberRole = "all";
let officialStreamerData = null;
let twitchStreamerChannels = null;
const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
const siteTabList = document.querySelector(".section-tabs");
let smoother = null;

function setTheme(theme) {
  const isDark = theme === "dark";
  root.dataset.theme = isDark ? "dark" : "light";
  themeToggle.setAttribute("aria-pressed", String(isDark));
  themeToggle.setAttribute("aria-label", isDark ? "Activar modo claro" : "Activar modo oscuro");
  themeLabel.textContent = isDark ? "Modo claro" : "Modo oscuro";
  themeIcon.textContent = isDark ? "☀" : "☾";
  themeColor.content = isDark ? "#100e13" : "#e8dfce";
}

let savedTheme;
try {
  savedTheme = localStorage.getItem("lineage-clan-theme");
} catch (error) {
  console.warn("No se pudo leer la preferencia de tema guardada.", error);
}
setTheme(savedTheme === "light" ? "light" : "dark");

themeToggle.addEventListener("click", () => {
  const nextTheme = root.dataset.theme === "dark" ? "light" : "dark";
  setTheme(nextTheme);
  try {
    localStorage.setItem("lineage-clan-theme", nextTheme);
  } catch (error) {
    console.warn("No se pudo guardar la preferencia de tema.", error);
  }
});

function activateSiteTab(section, options = {}) {
  const tabs = [...siteTabList.querySelectorAll("[data-site-tab]")];
  const selectedTab = tabs.find((tab) => tab.dataset.siteTab === section);
  const selectedPanel = document.querySelector(`[data-site-panel="${section}"]`);
  if (!selectedTab || !selectedPanel) {
    return false;
  }

  const activeTab = tabs.find((tab) => tab.getAttribute("aria-selected") === "true");
  const activeIndex = tabs.indexOf(activeTab);
  const selectedIndex = tabs.indexOf(selectedTab);
  const isChangingPanel = activeTab !== selectedTab;

  tabs.forEach((tab) => {
    const active = tab === selectedTab;
    tab.setAttribute("aria-selected", String(active));
    tab.tabIndex = active ? 0 : -1;
    tab.classList.toggle("is-active", active);
  });
  document.querySelectorAll("[data-site-panel]").forEach((panel) => {
    panel.hidden = panel !== selectedPanel;
  });
  if (options.focus) {
    selectedTab.focus();
  }
  if (!options.keepScroll) {
    if (smoother) {
      smoother.scrollTo(0, true);
    } else {
      window.scrollTo({ top: 0, behavior: reducedMotion ? "auto" : "smooth" });
    }
  }
  if (isChangingPanel && !reducedMotion && window.gsap) {
    const direction = selectedIndex > activeIndex ? 1 : -1;
    gsap.fromTo(selectedPanel, { autoAlpha: 0, x: direction * 48, y: 8 }, {
      autoAlpha: 1,
      x: 0,
      y: 0,
      duration: 0.4,
      ease: "power3.out",
      clearProps: "transform",
      overwrite: "auto"
    });
  }
  if (section === "members" && discordMembersRefreshInterval === undefined) {
    updateDiscordMembers();
    discordMembersRefreshInterval = window.setInterval(updateDiscordMembers, 300_000);
  } else if (section !== "members" && discordMembersRefreshInterval !== undefined) {
    window.clearInterval(discordMembersRefreshInterval);
    discordMembersRefreshInterval = undefined;
  }
  window.requestAnimationFrame(() => {
    if (window.ScrollTrigger) {
      ScrollTrigger.refresh();
    }
  });
  return true;
}

siteTabList.addEventListener("click", (event) => {
  if (!(event.target instanceof Element)) {
    return;
  }
  const tab = event.target.closest("[data-site-tab]");
  if (tab) {
    const section = tab.dataset.siteTab;
    if (activateSiteTab(section)) {
      const nextHash = `#panel-${section}`;
      if (location.hash !== nextHash) {
        history.pushState(null, "", nextHash);
      }
    }
  }
});

siteTabList.addEventListener("keydown", (event) => {
  const tabs = [...siteTabList.querySelectorAll("[data-site-tab]")];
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
  const section = tabs[nextIndex].dataset.siteTab;
  activateSiteTab(section, { focus: true });
  const nextHash = `#panel-${section}`;
  if (location.hash !== nextHash) {
    history.pushState(null, "", nextHash);
  }
});

function scrollToHash(hash, smooth) {
  const target = hash && hash !== "#" ? document.getElementById(hash.slice(1)) : null;
  const panel = target?.closest("[data-site-panel]");
  if (panel) {
    activateSiteTab(panel.dataset.sitePanel, { keepScroll: true });
  } else if (!target) {
    activateSiteTab("inicio", { keepScroll: true });
  }

  window.requestAnimationFrame(() => {
    if (smoother) {
      smoother.scrollTo(target || 0, smooth, "top top");
    } else if (target) {
      target.scrollIntoView({ behavior: smooth && !reducedMotion ? "smooth" : "auto", block: "start" });
    } else {
      window.scrollTo({ top: 0, behavior: smooth && !reducedMotion ? "smooth" : "auto" });
    }
  });
}

document.addEventListener("click", (event) => {
  if (
    event.defaultPrevented ||
    event.button !== 0 ||
    event.metaKey ||
    event.ctrlKey ||
    event.shiftKey ||
    event.altKey ||
    !(event.target instanceof Element)
  ) {
    return;
  }
  const link = event.target.closest('a[href^="#"]');
  if (!link) {
    return;
  }
  const hash = link.getAttribute("href");
  if (hash !== "#" && !document.getElementById(hash.slice(1))) {
    return;
  }
  event.preventDefault();
  const nextUrl = hash === "#" ? `${location.pathname}${location.search}` : hash;
  const nextHash = hash === "#" ? "" : hash;
  if (location.hash !== nextHash) {
    history.pushState(null, "", nextUrl);
  }
  scrollToHash(hash, true);
});

window.addEventListener("popstate", () => {
  scrollToHash(location.hash, false);
});

const discordLogin = document.querySelector("#discord-login");
const discordUser = document.querySelector("#discord-user");
const adminLink = document.querySelector("#admin-link");
const discordUserName = document.querySelector("#discord-user-name");
const discordUserAvatar = document.querySelector("#discord-user-avatar");

async function updateDiscordUser() {
  const response = await fetch("/auth/me", {
    headers: { Accept: "application/json" },
    cache: "no-store"
  });
  if (!response.ok) {
    throw new Error(`El endpoint de sesión respondió ${response.status}.`);
  }

  const auth = await response.json();
  const user = auth.authenticated ? auth.user : null;
  discordLogin.hidden = Boolean(user);
  discordUser.hidden = !user;
  adminLink.hidden = !user || !auth.is_admin;

  if (user) {
    discordUserName.textContent = user.global_name || user.username;
    discordUserAvatar.alt = user.global_name || user.username;
    if (user.avatar_url) {
      discordUserAvatar.src = user.avatar_url;
    } else {
      discordUserAvatar.removeAttribute("src");
    }
  }
}

updateDiscordUser().catch((error) => {
  console.error("No se pudo consultar la sesión de Discord:", error);
});

async function updateSiteCopy() {
  const response = await fetch("/api/content", {
    headers: { Accept: "application/json" },
    cache: "no-store"
  });
  if (!response.ok) {
    throw new Error(`El endpoint de contenido respondió ${response.status}.`);
  }
  const content = await response.json();
  if (!content || typeof content !== "object" || Array.isArray(content)) {
    throw new Error("La respuesta de contenido no tiene el formato esperado.");
  }
  siteCopy = content;

  document.querySelectorAll("[data-copy]").forEach((element) => {
    const value = content[element.dataset.copy];
    if (typeof value !== "string") {
      return;
    }
    if (element instanceof HTMLMetaElement && element.name === "description") {
      element.content = value;
    } else {
      element.textContent = value;
    }
  });
  if (officialStreamerData) {
    renderOfficialStreamers(officialStreamerData);
  }
  if (twitchStreamerChannels) {
    renderStreamers(twitchStreamerChannels);
  }
  if (publicServerState) {
    renderPublicServerState(publicServerState);
  }
  if (discordMembersData) {
    renderDiscordMembers(discordMembersData);
  } else if (discordMembersError) {
    renderMembersMessage(discordMembersError.title, discordMembersError.description);
  }
}

updateSiteCopy().catch((error) => {
  console.error("No se pudo cargar el contenido editable del sitio:", error);
});

document.querySelector("#discord-logout").addEventListener("click", async () => {
  try {
    const response = await fetch("/auth/logout", { method: "POST" });
    if (!response.ok) {
      throw new Error(`El endpoint de cierre de sesión respondió ${response.status}.`);
    }
    await updateDiscordUser();
  } catch (error) {
    console.error("No se pudo cerrar la sesión de Discord:", error);
  }
});

const streamerSection = document.querySelector("#streamers");
const streamerGrid = document.querySelector("#streamer-grid");
const streamerStatus = document.querySelector("#streamer-update");
const twitchApiUrl = streamerSection.dataset.apiUrl.trim();
const officialStreamerGrid = document.querySelector("#official-streamer-grid");
let streamerRefreshInterval;

function renderOfficialStreamers(streamers) {
  officialStreamerGrid.replaceChildren();
  if (streamers.length === 0) {
    const emptyMessage = document.createElement("p");
    emptyMessage.className = "official-streamer-empty";
    emptyMessage.textContent = siteCopy["official_streamers.empty"] || "Pronto presentaremos a los streamers oficiales del clan.";
    officialStreamerGrid.append(emptyMessage);
    return;
  }

  streamers.forEach((streamer) => {
    const card = document.createElement("a");
    card.className = "official-streamer-card";
    card.href = `https://www.twitch.tv/${encodeURIComponent(streamer.login)}`;
    card.target = "_blank";
    card.rel = "noopener noreferrer";

    const monogram = document.createElement("span");
    monogram.className = "official-streamer-monogram";
    monogram.setAttribute("aria-hidden", "true");
    monogram.textContent = (streamer.display_name || streamer.login).slice(0, 1).toUpperCase();

    const details = document.createElement("span");
    details.className = "official-streamer-details";
    const name = document.createElement("strong");
    name.textContent = streamer.display_name || streamer.login;
    const tagline = document.createElement("span");
    tagline.textContent = streamer.tagline || `@${streamer.login}`;
    details.append(name, tagline);

    const arrow = document.createElement("span");
    arrow.className = "official-streamer-arrow";
    arrow.setAttribute("aria-hidden", "true");
    arrow.textContent = "↗";
    card.setAttribute("aria-label", `Visitar el canal de Twitch de ${streamer.display_name || streamer.login}`);
    card.append(monogram, details, arrow);
    officialStreamerGrid.append(card);
  });
}

async function updateOfficialStreamers() {
  const response = await fetch("/api/official-streamers", {
    headers: { Accept: "application/json" },
    cache: "no-store"
  });
  if (!response.ok) {
    throw new Error(`El endpoint de streamers oficiales respondió ${response.status}.`);
  }
  const streamers = await response.json();
  if (!Array.isArray(streamers)) {
    throw new Error("La respuesta de streamers oficiales no es una lista.");
  }
  officialStreamerData = streamers;
  renderOfficialStreamers(streamers);
}

updateOfficialStreamers().catch((error) => {
  console.error("No se pudieron cargar los streamers oficiales:", error);
});

const currentServerName = document.querySelector("#current-server-name");
const currentServerDescription = document.querySelector("#current-server-description");
const currentServerLink = document.querySelector("#current-server-link");
const serverHistoryToggle = document.querySelector("#server-history-toggle");
const serverHistoryCount = document.querySelector("#server-history-count");
const serverHistoryPanel = document.querySelector("#server-history");

function formatServerDate(timestamp) {
  const date = new Date(timestamp);
  return Number.isNaN(date.getTime())
    ? "Fecha desconocida"
    : date.toLocaleDateString("es-ES", { year: "numeric", month: "short", day: "numeric" });
}

function renderServerHistory(history) {
  serverHistoryPanel.replaceChildren();
  if (history.length === 0) {
    const emptyMessage = document.createElement("p");
    emptyMessage.className = "server-history-empty";
    emptyMessage.textContent = "Todavía no hay reinos anteriores. El servidor actual se archivará al cambiarlo desde el panel admin.";
    serverHistoryPanel.append(emptyMessage);
    return;
  }

  const list = document.createElement("ol");
  list.className = "server-history-list";
  history.forEach((server) => {
    const item = document.createElement("li");
    item.className = "server-history-item";
    const link = document.createElement("a");
    link.className = "server-history-link";
    link.href = server.url;
    link.target = "_blank";
    link.rel = "noopener noreferrer";
    link.textContent = server.name;
    const dates = document.createElement("span");
    dates.className = "server-history-dates";
    dates.textContent = `${formatServerDate(server.started_at)} — ${formatServerDate(server.ended_at)}`;
    item.append(link, dates);
    list.append(item);
  });
  serverHistoryPanel.append(list);
}

function renderPublicServerState(state) {
  publicServerState = state;
  const current = state.current;
  currentServerName.textContent = current?.name || "Servidor por anunciar";
  currentServerDescription.textContent = current
    ? `El clan combate en este reino desde ${formatServerDate(current.started_at)}.`
    : "Configura el reino actual desde el panel admin.";
  currentServerLink.hidden = !current;
  if (current) {
    currentServerLink.href = current.url;
    currentServerLink.replaceChildren(document.createTextNode("Visitar servidor "));
    const arrow = document.createElement("span");
    arrow.setAttribute("aria-hidden", "true");
    arrow.textContent = "↗";
    currentServerLink.append(arrow);
  }

  serverHistoryCount.textContent = String(state.history.length);
  serverHistoryToggle.setAttribute(
    "aria-label",
    `Mostrar historial de ${state.history.length} ${state.history.length === 1 ? "servidor" : "servidores"}`
  );
  renderServerHistory(state.history);
  serverHistoryPanel.hidden = serverHistoryToggle.getAttribute("aria-expanded") !== "true";

  const heroEyebrow = document.querySelector('[data-copy="hero.eyebrow"]');
  if (heroEyebrow) {
    const template = siteCopy["hero.eyebrow"] || "Lineage II · [Nombre del servidor] · Reclutando";
    heroEyebrow.textContent = template.replace(
      "[Nombre del servidor]",
      current?.name || "Servidor por anunciar"
    );
  }
}

serverHistoryToggle.addEventListener("click", () => {
  const expanded = serverHistoryToggle.getAttribute("aria-expanded") !== "true";
  serverHistoryToggle.setAttribute("aria-expanded", String(expanded));
  serverHistoryPanel.hidden = !expanded;
});

async function updatePublicServerState() {
  const response = await fetch("/api/servers", {
    headers: { Accept: "application/json" },
    cache: "no-store"
  });
  if (!response.ok) {
    throw new Error(`El endpoint de servidores respondió ${response.status}.`);
  }
  const state = await response.json();
  const validCurrent = state?.current === null || (
    state?.current &&
    typeof state.current.name === "string" &&
    typeof state.current.url === "string" &&
    typeof state.current.started_at === "string"
  );
  const validHistory = Array.isArray(state?.history) && state.history.every((server) =>
    typeof server.name === "string" &&
    typeof server.url === "string" &&
    typeof server.started_at === "string" &&
    typeof server.ended_at === "string"
  );
  if (!validCurrent || !validHistory) {
    throw new Error("La respuesta del historial de servidores no tiene el formato esperado.");
  }
  renderPublicServerState(state);
}

updatePublicServerState().catch((error) => {
  currentServerName.textContent = "Servidor no disponible";
  currentServerDescription.textContent = "No se pudo consultar el servidor actual.";
  console.error("No se pudo cargar el servidor y su historial:", error);
});

const membersRoster = document.querySelector("#members-roster");

function renderMembersMessage(title, description) {
  const empty = document.createElement("div");
  empty.className = "members-empty";
  const crest = document.createElement("span");
  crest.className = "members-crest";
  crest.setAttribute("aria-hidden", "true");
  crest.textContent = "II";
  const details = document.createElement("div");
  const status = document.createElement("p");
  status.className = "members-status";
  status.textContent = "ROSTER DEL CLAN / DISCORD";
  const heading = document.createElement("h3");
  heading.textContent = title;
  const message = document.createElement("p");
  message.textContent = description;
  details.append(status, heading, message);
  empty.append(crest, details);
  membersRoster.replaceChildren(empty);
}

function isDiscordAvatarUrl(value) {
  if (typeof value !== "string") {
    return false;
  }
  try {
    const url = new URL(value);
    return url.protocol === "https:" &&
      url.hostname === "cdn.discordapp.com" &&
      url.pathname.startsWith("/avatars/");
  } catch {
    return false;
  }
}

function isDiscordRoleColor(value) {
  return typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value);
}

function renderDiscordMembers(data) {
  discordMembersData = data;
  discordMembersError = null;
  if (data.members.length === 0) {
    renderMembersMessage(
      siteCopy["members.none_title"] || "No hay integrantes para mostrar.",
      siteCopy["members.none"] || "No se encontraron usuarios con el rol Lineage2 en el servidor."
    );
    return;
  }

  const rolesById = new Map();
  data.members.forEach((member) => {
    member.roles.forEach((role) => rolesById.set(role.id, role));
  });
  const roles = [...rolesById.values()].sort((first, second) => {
    const leaderPriority = Number(second.is_leader) - Number(first.is_leader);
    return leaderPriority || first.name.localeCompare(second.name, "es");
  });
  if (selectedMemberRole !== "all" && !rolesById.has(selectedMemberRole)) {
    selectedMemberRole = "all";
  }
  const roleCounts = new Map(roles.map((role) => [role.id, 0]));
  data.members.forEach((member) => {
    member.roles.forEach((role) => roleCounts.set(role.id, roleCounts.get(role.id) + 1));
  });
  const selectedRole = rolesById.get(selectedMemberRole);
  const displayedMembers = selectedRole
    ? data.members.filter((member) => member.roles.some((role) => role.id === selectedRole.id))
    : data.members;

  const count = document.createElement("p");
  count.className = "members-count";
  count.textContent = selectedRole
    ? `${displayedMembers.length} ${displayedMembers.length === 1 ? "integrante" : "integrantes"} con el rol ${selectedRole.name}`
    : `${data.members.length} ${data.members.length === 1 ? "integrante activo" : "integrantes activos"} con el rol Lineage2`;
  const filters = document.createElement("div");
  filters.className = "members-role-filters";
  filters.setAttribute("role", "group");
  filters.setAttribute("aria-label", "Filtrar miembros por rol");

  const addRoleFilter = (id, name, memberCount, color) => {
    const button = document.createElement("button");
    button.className = "members-role-filter";
    button.type = "button";
    button.textContent = `${name} · ${memberCount}`;
    button.title = name;
    button.setAttribute("aria-pressed", String(selectedMemberRole === id));
    button.style.setProperty("--role-color", color);
    button.addEventListener("click", () => {
      selectedMemberRole = id;
      renderDiscordMembers(data);
    });
    filters.append(button);
  };
  addRoleFilter("all", "Todos", data.members.length, "#D8B568");
  roles.forEach((role) => addRoleFilter(role.id, role.name, roleCounts.get(role.id), role.color));

  const grid = document.createElement("div");
  grid.className = "members-grid";
  displayedMembers.forEach((member) => {
    const card = document.createElement("article");
    card.className = "member-card";
    const avatar = document.createElement("div");
    avatar.className = "member-avatar";
    const fallback = document.createElement("span");
    fallback.className = "member-avatar-fallback";
    fallback.setAttribute("aria-hidden", "true");
    fallback.textContent = Array.from(member.display_name.trim())[0]?.toUpperCase() || "?";

    if (isDiscordAvatarUrl(member.avatar_url)) {
      const image = document.createElement("img");
      image.src = member.avatar_url;
      image.alt = "";
      image.loading = "lazy";
      image.referrerPolicy = "no-referrer";
      image.addEventListener("error", () => image.replaceWith(fallback), { once: true });
      avatar.append(image);
    } else {
      avatar.append(fallback);
    }

    const details = document.createElement("div");
    details.className = "member-details";
    const role = document.createElement("span");
    role.className = "member-role";
    role.textContent = "LINEAGE II";
    const name = document.createElement("h3");
    name.textContent = member.display_name;
    const nameRow = document.createElement("div");
    nameRow.className = "member-name-row";
    nameRow.append(name);
    if (member.roles.length > 0) {
      const badges = document.createElement("div");
      badges.className = "member-badges";
      member.roles.forEach((memberRole) => {
        const badge = document.createElement("span");
        badge.className = "member-badge";
        badge.textContent = memberRole.name;
        badge.title = memberRole.name;
        badge.style.setProperty("--role-color", memberRole.color);
        badges.append(badge);
      });
      nameRow.append(badges);
    }
    details.append(role, nameRow);
    card.append(avatar, details);
    grid.append(card);
  });
  membersRoster.replaceChildren(count, filters, grid);
}

async function updateDiscordMembers() {
  membersRoster.setAttribute("aria-busy", "true");
  try {
    const response = await fetch("/api/members", {
      headers: { Accept: "application/json" },
      cache: "no-store"
    });
    if (response.status === 503) {
      const data = await response.json();
      discordMembersError = {
        title: "Sincronización pendiente",
        description: data.error || "La conexión con el roster de Discord aún no está configurada."
      };
      if (!discordMembersData) {
        renderMembersMessage(discordMembersError.title, discordMembersError.description);
      }
      return;
    }
    if (!response.ok) {
      throw new Error(`El endpoint de miembros respondió ${response.status}.`);
    }

    const data = await response.json();
    const validMembers = Array.isArray(data?.members) && data.members.every((member) =>
      typeof member.display_name === "string" &&
      member.display_name.trim().length > 0 &&
      (member.avatar_url === null || isDiscordAvatarUrl(member.avatar_url)) &&
      Array.isArray(member.roles) &&
      member.roles.every((role) =>
        typeof role.id === "string" &&
        typeof role.name === "string" &&
        role.name.trim().length > 0 &&
        typeof role.is_leader === "boolean" &&
        isDiscordRoleColor(role.color)
      )
    );
    if (!validMembers || typeof data.updated_at !== "string") {
      throw new Error("La respuesta de miembros de Discord no tiene el formato esperado.");
    }
    renderDiscordMembers(data);
  } catch (error) {
    discordMembersError = {
      title: "Miembros no disponibles",
      description: "No se pudo consultar el roster de Discord. Inténtalo más tarde."
    };
    if (!discordMembersData) {
      renderMembersMessage(discordMembersError.title, discordMembersError.description);
    } else {
      const count = membersRoster.querySelector(".members-count");
      if (count) {
        count.textContent = "No se pudo actualizar el roster de Discord.";
      }
    }
    console.error("No se pudieron cargar los miembros de Discord:", error);
  } finally {
    membersRoster.setAttribute("aria-busy", "false");
  }
}

function renderStreamers(channels) {
  streamerGrid.replaceChildren();

  if (channels.length === 0) {
    const emptyMessage = document.createElement("p");
    emptyMessage.className = "streamer-empty";
    emptyMessage.textContent = siteCopy["streamers.empty"] || "Aún no hay streamers configurados en el endpoint.";
    streamerGrid.append(emptyMessage);
    return;
  }

  channels.forEach((channel) => {
    const card = document.createElement("a");
    card.className = "official-streamer-card streamer-card";
    card.href = `https://www.twitch.tv/${encodeURIComponent(channel.login)}`;
    card.target = "_blank";
    card.rel = "noopener noreferrer";

    const fallbackAvatar = document.createElement("span");
    fallbackAvatar.className = "official-streamer-monogram streamer-avatar-fallback";
    fallbackAvatar.setAttribute("aria-hidden", "true");
    fallbackAvatar.textContent = (channel.display_name || channel.login).slice(0, 1).toUpperCase();

    if (typeof channel.avatar_url === "string" && channel.avatar_url.startsWith("https://")) {
      const avatar = document.createElement("img");
      avatar.className = "streamer-avatar";
      avatar.src = channel.avatar_url;
      avatar.alt = "";
      avatar.loading = "lazy";
      avatar.referrerPolicy = "no-referrer";
      avatar.addEventListener("error", () => avatar.replaceWith(fallbackAvatar), { once: true });
      card.append(avatar);
    } else {
      card.append(fallbackAvatar);
    }

    const details = document.createElement("span");
    details.className = "official-streamer-details streamer-details";
    const name = document.createElement("strong");
    name.textContent = channel.display_name || channel.login;

    const liveStatus = document.createElement("span");
    liveStatus.className = `streamer-status streamer-card-status${channel.is_live ? " is-live" : ""}`;
    liveStatus.textContent = channel.not_found
      ? "No encontrado"
      : channel.is_live
        ? `En directo · ${channel.viewer_count.toLocaleString("es-ES")} viendo`
        : "Fuera de línea";

    const title = document.createElement("span");
    title.className = "streamer-card-title";
    title.textContent = channel.title || channel.game_name || "Sin título de transmisión";
    title.title = title.textContent;

    details.append(name, liveStatus, title);
    card.setAttribute(
      "aria-label",
      `Ver el canal de Twitch de ${channel.display_name || channel.login}: ${title.textContent}`
    );
    card.append(details);
    const arrow = document.createElement("span");
    arrow.className = "official-streamer-arrow";
    arrow.setAttribute("aria-hidden", "true");
    arrow.textContent = "↗";
    card.append(arrow);
    streamerGrid.append(card);
  });
}

async function updateStreamers() {
  if (!twitchApiUrl) {
    streamerStatus.textContent = "La integración de Twitch está pendiente de configuración.";
    streamerGrid.setAttribute("aria-busy", "false");
    return;
  }

  streamerGrid.setAttribute("aria-busy", "true");
  try {
    const response = await fetch(twitchApiUrl, { headers: { Accept: "application/json" } });
    if (response.status === 503) {
      const data = await response.json();
      streamerStatus.textContent = data.error || "La integración de Twitch está pendiente de configuración.";
      window.clearInterval(streamerRefreshInterval);
      streamerRefreshInterval = undefined;
      return;
    }
    if (!response.ok) {
      throw new Error(`El endpoint respondió ${response.status}.`);
    }
    const data = await response.json();
    if (!Array.isArray(data.channels)) {
      throw new Error("La respuesta de Twitch no tiene el formato esperado.");
    }
    twitchStreamerChannels = data.channels;
    renderStreamers(data.channels);
    const updatedAt = new Date(data.updated_at);
    if (!data.filters_configured) {
      streamerStatus.textContent = "Configura palabras de título o etiquetas en el panel admin para activar la búsqueda.";
    } else {
      const category = data.category ? ` · ${data.category}` : " · todas las categorías";
      streamerStatus.textContent = `${data.channels.length} coincidencias entre ${data.scanned_count} directos analizados${category} · actualizado ${updatedAt.toLocaleTimeString("es-ES", { hour: "2-digit", minute: "2-digit" })}`;
    }
  } catch (error) {
    streamerStatus.textContent = "No se pudieron cargar los canales. Revisa el endpoint y la configuración de Twitch.";
    console.error("Error al actualizar los streamers de Twitch:", error);
  } finally {
    streamerGrid.setAttribute("aria-busy", "false");
  }
}

if (twitchApiUrl) {
  updateStreamers();
  streamerRefreshInterval = window.setInterval(updateStreamers, 60_000);
} else {
  streamerStatus.textContent = "La integración de Twitch está pendiente de configuración.";
  streamerGrid.setAttribute("aria-busy", "false");
}

const missingAnimationLibraries = ["gsap", "ScrollTrigger", "ScrollSmoother", "anime"]
  .filter((library) => !window[library]);

if (missingAnimationLibraries.length > 0) {
  console.error("No se pudieron cargar las librerías de animación requeridas:", missingAnimationLibraries.join(", "));
} else {
  gsap.registerPlugin(ScrollTrigger, ScrollSmoother);

  if (!reducedMotion) {
    smoother = ScrollSmoother.create({
      wrapper: "#smooth-wrapper",
      content: "#smooth-content",
      smooth: 0.8,
      smoothTouch: 0.1,
      effects: true
    });

    anime({
      targets: ".art-sigil",
      rotate: ["-12deg", "12deg"],
      scale: [0.92, 1.08],
      duration: 2600,
      direction: "alternate",
      easing: "easeInOutSine",
      loop: true
    });
  }
}

if (location.hash) {
  scrollToHash(location.hash, false);
}
