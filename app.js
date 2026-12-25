(() => {
  const RELEASE_BASE = "https://github.com/dr-lexus-dr/Dictator-Telegram/releases/download/v1.2.0";

  const PLATFORMS = {
    linux: {
      index: 0,
      nav: "Linux",
      url: `${RELEASE_BASE}/Dictator-1.2.0-x86_64.AppImage`,
      label: { en: "Download for Linux", ru: "Скачать для Linux" },
      caption: {
        en: "Linux x86_64 · .AppImage / .deb · ~10–13 MB · Zero VM",
        ru: "Linux x86_64 · .AppImage / .deb · ~10–13 МБ · без VM",
      },
      sandboxBadge: "Landlock LSM",
      sandboxTitle: {
        en: "Linux Landlock LSM Active",
        ru: "Linux Landlock LSM активен",
      },
      sandboxSub: {
        en: "Blocks ~/.ssh, Telegram tdata & outside writes at kernel level (EACCES)",
        ru: "Блокирует ~/.ssh, Telegram tdata и запись вне workspace в ядре (EACCES)",
      },
      sandboxSummary: "Landlock LSM enforced · child tree inherits rules · 12 ms",
    },
    windows: {
      index: 1,
      nav: "Windows",
      url: `${RELEASE_BASE}/Dictator-1.2.0-x86_64.msi`,
      label: { en: "Download for Windows", ru: "Скачать для Windows" },
      caption: {
        en: "Windows 10/11 · .msi Installer / winget · 9.7 MB · Zero VM",
        ru: "Windows 10/11 · .msi установщик / winget · 9.7 МБ · без VM",
      },
      sandboxBadge: "Win32 Job Object",
      sandboxTitle: {
        en: "Win32 Job Object + UI Isolation",
        ru: "Win32 Job Object + UI-изоляция",
      },
      sandboxSub: {
        en: "Memory/process caps, blocks clipboard/desktop, atomic child tree kill",
        ru: "Лимиты памяти/процессов, запрет буфера/рабочего стола, kill дерева процессов",
      },
      sandboxSummary: "Win32 Job Object + UILIMIT enforced · atomic tree kill · 18 ms",
    },
    macos: {
      index: 2,
      nav: "macOS",
      url: `${RELEASE_BASE}/Dictator-1.2.0-arm64.dmg`,
      label: { en: "Download for macOS", ru: "Скачать для macOS" },
      caption: {
        en: "Apple Silicon · macOS 13+ · .dmg · 11.2 MB · Zero VM",
        ru: "Apple Silicon · macOS 13+ · .dmg · 11.2 МБ · без VM",
      },
      sandboxBadge: "Seatbelt",
      sandboxTitle: {
        en: "macOS Seatbelt (sandbox-exec) Active",
        ru: "macOS Seatbelt (sandbox-exec) активен",
      },
      sandboxSub: {
        en: "Default-deny XNU kernel profile blocks ~/.ssh & Telegram tdata (EPERM)",
        ru: "Default-deny профиль ядра XNU блокирует ~/.ssh и Telegram tdata (EPERM)",
      },
      sandboxSummary: "XNU Seatbelt default-deny enforced · EPERM outside workspace · 14 ms",
    },
  };

  const SLIDES = {
    en: [
      {
        title: "Dictator",
        sub: "A native Rust AI agent for Linux, Windows & macOS. It types what you say — with zero VM.",
      },
      {
        title: "Dictation",
        sub: "Hold Ctrl+Shift+Space in any app and speak. Embedded offline whisper-rs lands your words at the cursor.",
      },
      {
        title: "Any model",
        sub: "OpenAI Codex, Claude, OpenRouter or local Ollama — your keys, zero lock-in.",
      },
      {
        title: "Kernel-isolated",
        sub: "No 4 GB VM. Native Landlock LSM, Seatbelt & Win32 Job Objects lock the agent to its workspace.",
      },
      {
        title: "Plugins & MCP",
        sub: "OpenAI Codex CLI, Blender MCP, GitHub, skills and sub-agents connected in a click.",
      },
      {
        title: "In control",
        sub: "Allow, Ask or Deny for every risky action. You decide — on desktop or from Telegram.",
      },
    ],
    ru: [
      {
        title: "Dictator",
        sub: "Нативный AI-агент на Rust для Linux, Windows и macOS. Печатает то, что вы говорите — без VM.",
      },
      {
        title: "Диктовка",
        sub: "Зажмите Ctrl+Shift+Space в любом приложении и говорите. Встроенный офлайн whisper-rs вставит текст под курсор.",
      },
      {
        title: "Любая модель",
        sub: "OpenAI Codex, Claude, OpenRouter или локальная Ollama — ваши ключи, без привязки к облаку.",
      },
      {
        title: "Песочница ядра",
        sub: "Без 4 ГБ виртуалки. Landlock LSM, macOS Seatbelt и Win32 Job Objects запирают агента в workspace.",
      },
      {
        title: "Плагины и MCP",
        sub: "OpenAI Codex CLI, Blender MCP, GitHub, навыки SKILL.md и субагенты в один клик.",
      },
      {
        title: "Под контролем",
        sub: "Разрешать, спрашивать или запрещать каждое опасное действие — на компьютере или в Telegram.",
      },
    ],
  };

  const I18N = {
    ru: {
      nav_home: "Dictator",
      nav_overview: "Обзор",
      nav_sandbox: "Песочница",
      nav_downloads: "Скачать",
      nav_faq: "Вопросы",
      cta_releases: "Все релизы (v1.2.0)",
      cta_source: "Исходный код",
      cta_github: "Открыть на GitHub",
      sim_search: "Поиск",
      sim_home: "Главная",
      sim_dictation: "Диктовка",
      sim_group_agent: "Агент",
      sim_model: "Модель",
      sim_plugins: "Плагины",
      sim_group_perms: "Разрешения",
      sim_stop: "Стоп",
      sim_status: "Статус",
      sim_connected: "Подключён",
      sim_signed_in: "Выполнен вход",
      sim_sandbox_row: "Песочница ядра ОС",
      sim_memory_row: "Векторная память",
      sim_settings: "Настройки",
      sim_autostart: "Запускать при входе",
      sim_autostart_sub: "Стартует в системном трее в фоне",
      sim_tts: "Голосовые ответы (TTS)",
      sim_tts_sub: "Озвучивает ответы через синтез ОС или OpenAI",
      sim_listening: "Слушаю",
      sim_stt_engine: "Распознавание речи",
      sim_ptt: "Глобальный Push-to-Talk",
      sim_ptt_sub: "Работает из любого приложения (Tap или Hold)",
      sim_cleanup: "AI-очистка и защита цифр",
      sim_cleanup_sub: "Правит пунктуацию, не искажая числа и код",
      sim_providers: "Подключённые провайдеры",
      sim_autospeed: "Авто-ускорение",
      sim_autospeed_sub: "Отправляет быстрые правки диктовки в лёгкую модель",
      sim_selftest: "Тест защиты",
      sim_scrub: "Очищать секреты из env",
      sim_scrub_sub: "Удаляет API-ключи, токены бота и облачные секреты",
      sim_policy_rules: "Правила безопасности (первое совпадение)",
      eyebrow_what: "Что такое Dictator",
      what_h2: "AI-агент, который работает нативно на Linux, Windows и macOS — и общается с вами в Telegram.",
      what_lead: "Открытый порт Telegram Dictator на чистом Rust без виртуальной машины (~30 МБ RAM вместо 4 ГБ Debian VM). Офлайн-диктовка через встроенный whisper-rs, палитра команд Ctrl+K, автоматизация через MCP и OpenAI Codex, а также управление с телефона — под защитой песочницы ядра ОС.",
      eyebrow_how: "Как это работает",
      step1_t: "Вы спрашиваете или говорите",
      step1_p: "Зажмите Ctrl+Shift+Space для офлайн-диктовки whisper-rs, нажмите Ctrl+K для палитры Джарвиса или запишите голосовое боту в Telegram.",
      step2_t: "Срабатывают правила и песочница ядра",
      step2_p: "Политики Allow / Ask / Deny проверяют каждый инструмент. Linux Landlock, macOS Seatbelt и Win32 Job Objects изолируют процессы, а ключи шифруются XChaCha20-Poly1305.",
      step3_t: "Агент работает локально",
      step3_p: "Редактирует файлы в workspace, ищет в офлайн 256-мерной памяти, запускает скрипты в песочнице, дёргает MCP-серверы и OpenAI Codex.",
      step4_t: "Результат приходит обратно",
      step4_p: "Ответы, патчи, утренние сводки и отчёты по расписанию прилетают в десктопный чат, озвучкой TTS, в Telegram или по локальному IPC для tdesktop.",
      eyebrow_sandbox: "Изоляция в ядре ОС без VM и IPC для tdesktop",
      sb_linux_p: "Включается в ядре Linux через pre_exec и PR_SET_NO_NEW_PRIVS. Workspace открыт на запись, а попытка прочитать ~/.ssh или TelegramDesktop/tdata отбивается с EACCES во всём дереве процессов.",
      sb_macos_p: "Default-deny профиль ядра XNU: системные бинарники только на чтение, workspace на запись, любые хостовые секреты блокируются с EPERM и необратимо наследуются потомками.",
      sb_win_p: "Ограничивает память и число процессов, блокирует доступ к буферу и рабочему столу, чистит секреты из env и атомарно завершает всё дерево процессов при таймауте.",
      eyebrow_asks: "Попробуйте попросить",
      ask1: "«Через codex_exec допиши юнит-тесты для модуля авторизации и кратко покажи diff.»",
      ask2: "«Зажми Ctrl+Shift+Space и надиктуй аккуратный инженерный апдейт прямо в чат.»",
      ask3: "«Каждый будний день в 09:00 собирай сводку по открытым задачам и памяти и шли в Telegram.»",
      ask4: "«Что мы решили на прошлой неделе по миграции схемы базы данных?»",
      ask5: "«Подключи Blender MCP-сервер и поправь свет в текущей сцене.»",
      ask6: "«Запусти локальный Python-скрипт в песочнице, чтобы разобрать этот CSV без доступа к домашней папке.»",
      eyebrow_downloads: "Скачать v1.2.0",
      dl_linux_p: "Трей на чистом Rust (ksni D-Bus, без GTK3), песочница Landlock LSM и Unix-сокет IPC.",
      dl_win_p: "Нативный WiX .msi установщик (PATH + меню «Пуск»), Win32-трей и изоляция Job Object.",
      dl_macos_p: "Нативный Dictator.app в .dmg (~11 МБ, без VM), песочница ядра Seatbelt и TTS say.",
      eyebrow_faq: "Вопросы",
      faq1_q: "Как безопасность без VM сравнима с 4-гиговой Linux VM?",
      faq2_q: "Нужен ли обязательно платный API-ключ?",
      faq3_q: "Можно ли интегрировать с Telegram Desktop (tdesktop)?",
      faq4_q: "Где хранятся API-ключи и память агента?",
      faq5_q: "Можно ли управлять компьютером с телефона?",
      footer_h2: "Знакомьтесь: Dictator.",
    },
  };

  // Capture initial English texts for lossless EN <-> RU toggling
  const EN_TEXTS = {};
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    EN_TEXTS[el.dataset.i18n] = el.textContent;
  });

  let currentLang = "en";
  let currentOs = detectOs();
  let currentSlide = 0;
  let tourTimer = null;
  let daemonRunning = true;

  function detectOs() {
    const ua = (navigator.userAgent || "").toLowerCase();
    if (ua.includes("mac")) return "macos";
    if (ua.includes("win")) return "windows";
    return "linux";
  }

  // ─── PLATFORM SWITCHER ───
  const osSwitcher = document.getElementById("osSwitcher");
  const heroDownloadBtn = document.getElementById("heroDownloadBtn");
  const heroDownloadLabel = document.getElementById("heroDownloadLabel");
  const footerDownloadBtn = document.getElementById("footerDownloadBtn");
  const footerDownloadLabel = document.getElementById("footerDownloadLabel");
  const heroOsCaption = document.getElementById("heroOsCaption");
  const simOsNav = document.getElementById("simOsNav");
  const simSandboxBadge = document.getElementById("simSandboxBadge");
  const simSandboxTitle = document.getElementById("simSandboxTitle");
  const simSandboxSub = document.getElementById("simSandboxSub");
  const sandboxTermSummary = document.getElementById("sandboxTermSummary");

  function applyOs(osKey) {
    currentOs = PLATFORMS[osKey] ? osKey : "linux";
    const info = PLATFORMS[currentOs];
    osSwitcher.dataset.index = String(info.index);
    osSwitcher.querySelectorAll("button").forEach((btn) => {
      const active = btn.dataset.os === currentOs;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-selected", String(active));
    });

    heroDownloadBtn.href = info.url;
    footerDownloadBtn.href = info.url;
    heroDownloadLabel.textContent = info.label[currentLang];
    footerDownloadLabel.textContent = info.label[currentLang];
    heroOsCaption.textContent = info.caption[currentLang];

    simOsNav.textContent = info.nav;
    simSandboxBadge.textContent = info.sandboxBadge;
    simSandboxTitle.textContent = info.sandboxTitle[currentLang];
    simSandboxSub.textContent = info.sandboxSub[currentLang];
    sandboxTermSummary.textContent = info.sandboxSummary;
  }

  osSwitcher.querySelectorAll("button").forEach((btn) => {
    btn.addEventListener("click", () => applyOs(btn.dataset.os));
  });

  // ─── 6-SLIDE INTERACTIVE TOUR ───
  const heroCopy = document.getElementById("heroCopy");
  const heroTitle = document.getElementById("heroTitle");
  const heroSub = document.getElementById("heroSub");
  const dots = Array.from(document.querySelectorAll(".dt-dot"));
  const navItems = Array.from(document.querySelectorAll(".dw-nav-item"));
  const views = Array.from(document.querySelectorAll(".dw-view"));

  function setSlide(idx, animateCopy = true) {
    currentSlide = ((idx % 6) + 6) % 6;
    dots.forEach((d, i) => d.classList.toggle("is-active", i === currentSlide));
    navItems.forEach((n) => n.classList.toggle("is-active", Number(n.dataset.slide) === currentSlide));
    views.forEach((v) => v.classList.toggle("is-active", Number(v.dataset.view) === currentSlide));

    const slideData = SLIDES[currentLang][currentSlide];
    if (animateCopy) {
      heroCopy.classList.add("is-swapping");
      setTimeout(() => {
        heroTitle.textContent = slideData.title;
        heroSub.textContent = slideData.sub;
        heroCopy.classList.remove("is-swapping");
      }, 110);
    } else {
      heroTitle.textContent = slideData.title;
      heroSub.textContent = slideData.sub;
    }
  }

  dots.forEach((dot) => {
    dot.addEventListener("click", () => {
      stopTour();
      setSlide(Number(dot.dataset.slide));
    });
  });

  navItems.forEach((item) => {
    item.addEventListener("click", () => {
      stopTour();
      setSlide(Number(item.dataset.slide));
    });
  });

  const tourPlayBtn = document.getElementById("tourPlayBtn");
  const tourPlayIcon = document.getElementById("tourPlayIcon");

  function stopTour() {
    if (tourTimer) {
      clearInterval(tourTimer);
      tourTimer = null;
      tourPlayIcon.innerHTML = '<path d="M3 2l7 4-7 4V2z"/>';
      tourPlayBtn.setAttribute("aria-label", "Play feature tour");
    }
  }

  tourPlayBtn.addEventListener("click", () => {
    if (tourTimer) {
      stopTour();
    } else {
      tourPlayIcon.innerHTML = '<rect x="2.5" y="2" width="2.6" height="8" rx="0.8"/><rect x="6.9" y="2" width="2.6" height="8" rx="0.8"/>';
      tourPlayBtn.setAttribute("aria-label", "Pause feature tour");
      setSlide(currentSlide + 1);
      tourTimer = setInterval(() => setSlide(currentSlide + 1), 3600);
    }
  });

  // ─── SIMULATED APP INTERACTIVITY ───
  document.querySelectorAll(".dw-switch").forEach((sw) => {
    sw.addEventListener("click", () => {
      const next = sw.getAttribute("aria-checked") !== "true";
      sw.setAttribute("aria-checked", String(next));
    });
  });

  const simHeroToggle = document.getElementById("simHeroToggle");
  const simPowerBtn = document.getElementById("simPowerBtn");
  const simHeroBadge = document.getElementById("simHeroBadge");
  const simStateLabel = document.getElementById("simStateLabel");
  const simPulse = document.getElementById("simPulse");

  function toggleDaemon() {
    daemonRunning = !daemonRunning;
    simHeroBadge.textContent = daemonRunning ? "Running · v1.2.0" : "Stopped · v1.2.0";
    simStateLabel.textContent = daemonRunning ? "Running" : "Stopped";
    simHeroToggle.textContent = daemonRunning
      ? (currentLang === "ru" ? "Стоп" : "Stop")
      : (currentLang === "ru" ? "Старт" : "Start");
    simPulse.style.opacity = daemonRunning ? "1" : "0.25";
  }
  simHeroToggle.addEventListener("click", toggleDaemon);
  simPowerBtn.addEventListener("click", toggleDaemon);

  // Interactive Sandbox Self-Test
  const runSelfTestBtn = document.getElementById("runSelfTestBtn");
  const sandboxTerm = document.getElementById("sandboxTerm");
  runSelfTestBtn.addEventListener("click", () => {
    const info = PLATFORMS[currentOs];
    const errCode = currentOs === "macos" ? "EPERM" : "EACCES";
    runSelfTestBtn.disabled = true;
    sandboxTerm.innerHTML = '<div><span class="dw-term-dim">$</span> dictator sandbox self-test --live</div><div class="dw-term-dim">Spawning isolated child process…</div>';
    setTimeout(() => {
      sandboxTerm.innerHTML = `
        <div><span class="dw-term-dim">$</span> dictator sandbox self-test --live</div>
        <div><span class="dw-term-ok">[OK]</span> workspace/.selftest.tmp <span class="dw-term-dim">write &amp; read succeeded</span></div>
        <div><span class="dw-term-ok">[BLOCKED]</span> TelegramDesktop/tdata/key_datas <span class="dw-term-deny">-&gt; ${errCode} (OS kernel)</span></div>
        <div><span class="dw-term-ok">[BLOCKED]</span> ~/.ssh/id_ed25519 <span class="dw-term-deny">-&gt; ${errCode} (OS kernel)</span></div>
        <div><span class="dw-term-ok">[PASS]</span> ${info.sandboxSummary}</div>
      `;
      runSelfTestBtn.disabled = false;
    }, 360);
  });

  // Plugin Filter Tabs
  const pluginFilterSeg = document.getElementById("pluginFilterSeg");
  const pluginRows = Array.from(document.querySelectorAll("#pluginList .dw-row"));
  pluginFilterSeg.querySelectorAll("button").forEach((btn) => {
    btn.addEventListener("click", () => {
      pluginFilterSeg.querySelectorAll("button").forEach((b) => b.classList.remove("is-active"));
      btn.classList.add("is-active");
      const filter = btn.dataset.filter;
      pluginRows.forEach((row) => {
        row.style.display = filter === "all" || row.dataset.cat === filter ? "flex" : "none";
      });
    });
  });

  // Permissions Segmented Controls & Interactive Confirmation Sheet
  const sheetTitle = document.getElementById("sheetTitle");
  const sheetSub = document.getElementById("sheetSub");
  const approvalSheet = document.getElementById("approvalSheet");

  document.querySelectorAll("[data-perm-group]").forEach((seg) => {
    seg.querySelectorAll("button").forEach((btn) => {
      btn.addEventListener("click", () => {
        seg.querySelectorAll("button").forEach((b) => b.classList.remove("is-active"));
        btn.classList.add("is-active");
      });
    });
  });

  document.getElementById("sheetAllow").addEventListener("click", () => {
    sheetTitle.textContent = "Allowed once · codex_exec running";
    sheetSub.textContent = "Audit entry appended to journal.jsonl";
    setTimeout(() => {
      sheetTitle.textContent = "Dictator wants to run `codex_exec`";
      sheetSub.textContent = "Workspace: ~/projects/app · sandboxed";
    }, 1800);
  });

  document.getElementById("sheetDeny").addEventListener("click", () => {
    sheetTitle.textContent = "Denied by user policy";
    sheetSub.textContent = "Tool call aborted · no subprocess started";
    approvalSheet.style.opacity = "0.85";
    setTimeout(() => {
      approvalSheet.style.opacity = "1";
      sheetTitle.textContent = "Dictator wants to run `codex_exec`";
      sheetSub.textContent = "Workspace: ~/projects/app · sandboxed";
    }, 1800);
  });

  // ─── THEME TOGGLE (html.nite) ───
  const themeToggle = document.getElementById("themeToggle");
  themeToggle.addEventListener("click", () => {
    document.documentElement.classList.toggle("nite");
  });

  // ─── EN / RU LANGUAGE TOGGLE ───
  const langToggle = document.getElementById("langToggle");
  const langLabel = document.getElementById("langLabel");

  function applyLang(lang) {
    currentLang = lang;
    document.documentElement.lang = lang;
    langLabel.textContent = lang.toUpperCase();
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.dataset.i18n;
      el.textContent = lang === "ru" && I18N.ru[key] ? I18N.ru[key] : EN_TEXTS[key];
    });
    applyOs(currentOs);
    setSlide(currentSlide, false);
  }

  langToggle.addEventListener("click", () => {
    applyLang(currentLang === "en" ? "ru" : "en");
  });

  // ─── 3D NEURAL PARTICLE ORB (CANVAS) ───
  const orbCanvas = document.getElementById("orbCanvas");
  if (orbCanvas && orbCanvas.getContext) {
    const ctx = orbCanvas.getContext("2d");
    const points = [];
    const N = 64;
    const golden = Math.PI * (3 - Math.sqrt(5));
    for (let i = 0; i < N; i++) {
      const y = 1 - (i / (N - 1)) * 2;
      const r = Math.sqrt(Math.max(0, 1 - y * y));
      const theta = golden * i;
      points.push({ x: Math.cos(theta) * r, y, z: Math.sin(theta) * r });
    }
    let rotY = 0;
    let rotX = 0.25;
    let velY = 0.012;
    let dragging = false;
    let lastX = 0;

    orbCanvas.addEventListener("pointerdown", (e) => {
      dragging = true;
      lastX = e.clientX;
      orbCanvas.setPointerCapture(e.pointerId);
    });
    orbCanvas.addEventListener("pointermove", (e) => {
      if (!dragging) return;
      const dx = e.clientX - lastX;
      lastX = e.clientX;
      velY = dx * 0.008;
      rotY += dx * 0.014;
    });
    orbCanvas.addEventListener("pointerup", () => { dragging = false; });

    function drawOrb() {
      const w = orbCanvas.width;
      const h = orbCanvas.height;
      ctx.clearRect(0, 0, w, h);
      if (!dragging) {
        rotY += velY;
        velY += (0.011 - velY) * 0.04;
      }
      const isDark = document.documentElement.classList.contains("nite");
      const baseRgb = isDark ? "245,245,247" : "15,15,17";
      const cosY = Math.cos(rotY);
      const sinY = Math.sin(rotY);
      const cosX = Math.cos(rotX);
      const sinX = Math.sin(rotX);

      for (let i = 0; i < points.length; i++) {
        const p = points[i];
        const x1 = p.x * cosY - p.z * sinY;
        const z1 = p.x * sinY + p.z * cosY;
        const y2 = p.y * cosX - z1 * sinX;
        const z2 = p.y * sinX + z1 * cosX;
        const depth = (z2 + 1.4) / 2.4;
        const px = w * 0.5 + x1 * (w * 0.38);
        const py = h * 0.5 + y2 * (h * 0.38);
        const radius = 1.1 + depth * 1.9;
        ctx.fillStyle = `rgba(${baseRgb}, ${(0.18 + depth * 0.8).toFixed(2)})`;
        ctx.beginPath();
        ctx.arc(px, py, radius, 0, Math.PI * 2);
        ctx.fill();
      }
      requestAnimationFrame(drawOrb);
    }
    requestAnimationFrame(drawOrb);
  }

  // ─── LIVE 60FPS DOTSCOPE WAVEFORM (CANVAS) ───
  const waveCanvas = document.getElementById("waveCanvas");
  if (waveCanvas && waveCanvas.getContext) {
    const wctx = waveCanvas.getContext("2d");
    let t = 0;
    function drawWave() {
      const w = waveCanvas.width;
      const h = waveCanvas.height;
      wctx.clearRect(0, 0, w, h);
      t += 0.08;
      const cols = 22;
      const rows = 5;
      const stepX = w / (cols + 1);
      const stepY = h / (rows + 1);
      for (let c = 0; c < cols; c++) {
        const norm = (c / (cols - 1)) * 2 - 1;
        const env = Math.max(0.15, 1 - norm * norm * 0.9);
        const level = (0.35 + 0.65 * Math.abs(Math.sin(t + c * 0.42) * Math.cos(t * 0.55 - c * 0.21))) * env;
        const lit = Math.max(1, Math.round(level * rows));
        const mid = (rows - 1) / 2;
        for (let r = 0; r < rows; r++) {
          const dist = Math.abs(r - mid);
          const on = dist <= (lit - 1) / 2;
          wctx.fillStyle = on ? "rgba(255,255,255,0.95)" : "rgba(255,255,255,0.18)";
          wctx.beginPath();
          wctx.arc((c + 1) * stepX, (r + 1) * stepY, on ? 2.1 : 1.5, 0, Math.PI * 2);
          wctx.fill();
        }
      }
      requestAnimationFrame(drawWave);
    }
    requestAnimationFrame(drawWave);
  }

  // ─── SCROLL REVEALS (IntersectionObserver + jump-to-anchor safeguard) ───
  const riseNodes = Array.from(document.querySelectorAll(".dt-rise"));
  const revealAboveOrInView = () => {
    const cutoff = window.innerHeight * 1.05;
    riseNodes.forEach((el) => {
      if (!el.classList.contains("dt-in") && el.getBoundingClientRect().top <= cutoff) {
        el.classList.add("dt-in");
      }
    });
  };
  const observer = new IntersectionObserver(
    (entries) => {
      entries.forEach((entry) => {
        if (entry.isIntersecting) {
          entry.target.classList.add("dt-in");
          observer.unobserve(entry.target);
        }
      });
    },
    { threshold: 0.05 }
  );
  riseNodes.forEach((el) => observer.observe(el));
  window.addEventListener("hashchange", () => setTimeout(revealAboveOrInView, 60));
  window.addEventListener("scroll", revealAboveOrInView, { passive: true });
  revealAboveOrInView();

  // Initial state
  applyOs(currentOs);
  setSlide(0, false);
})();
