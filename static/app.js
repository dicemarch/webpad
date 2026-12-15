(() => {
  if ("serviceWorker" in navigator) {
    navigator.serviceWorker.register("/sw.js").catch(() => {});
  }

  const wsDot = document.getElementById("ws-dot");
  const wsStatus = document.getElementById("ws-status");
  const presetSelect = document.getElementById("preset-select");
  const motionBtn = document.getElementById("motion-btn");
  const calBtn = document.getElementById("cal-btn");
  const fsBtn = document.getElementById("fs-btn");
  const steerBar = document.getElementById("steer-bar");
  const steerFill = document.getElementById("steer-fill");
  const steerLabel = document.getElementById("steer-label");

  const layoutDrive = document.getElementById("layout-drive");
  const layoutGyro = document.getElementById("layout-gyro");
  const layoutStandard = document.getElementById("layout-standard");
  const gyroHoldPad = document.getElementById("gyro-hold-pad");
  const gyroLockBtn = document.getElementById("gyro-lock-btn");

  let ws = null;
  let motionEnabled = false;
  let zeroRoll = 0;
  let zeroPitch = 0;
  let lastRawRoll = 0;
  let lastRawPitch = 0;
  let gyroHeld = false;
  let gyroAlwaysOn = false;
  let currentConfig = {
    preset: "gta_drive",
    motion_mode: "tilt_steering",
    steer_max_deg: 45,
  };

  function send(obj) {
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify(obj));
    }
  }

  function connect() {
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    ws = new WebSocket(`${proto}//${location.host}/ws`);
    ws.onopen = () => {
      wsDot.classList.add("ok");
      wsStatus.textContent = "Connected";
    };
    ws.onclose = () => {
      wsDot.classList.remove("ok");
      wsStatus.textContent = "Reconnecting…";
      setTimeout(connect, 1200);
    };
    ws.onmessage = (ev) => {
      try {
        const msg = JSON.parse(ev.data);
        if (msg.t === "config" && msg.config) {
          applyConfig(msg.config);
        } else if (msg.t === "rumble" && navigator.vibrate) {
          const strength = Math.max(msg.large || 0, msg.small || 0);
          if (strength > 20) {
            navigator.vibrate(Math.min(120, Math.round((strength / 255) * 90)));
          }
        }
      } catch {}
    };
  }

  function applyConfig(cfg) {
    currentConfig = cfg;
    if (cfg.preset) {
      presetSelect.value = cfg.preset;
    }
    layoutDrive.classList.add("hidden");
    layoutGyro.classList.add("hidden");
    layoutStandard.classList.add("hidden");

    if (cfg.preset === "gta_gyro_aim" || cfg.motion_mode === "gyro_aim") {
      layoutGyro.classList.remove("hidden");
      steerBar.classList.add("hidden");
    } else if (cfg.preset === "standard" || cfg.motion_mode === "off") {
      layoutStandard.classList.remove("hidden");
      steerBar.classList.add("hidden");
    } else {
      layoutDrive.classList.remove("hidden");
      steerBar.classList.remove("hidden");
    }
  }

  presetSelect.addEventListener("change", () => {
    send({ t: "preset", preset: presetSelect.value });
  });

  // Multi-touch buttons
  document.querySelectorAll("[data-btn]").forEach((el) => {
    const btn = el.dataset.btn;
    const activePointers = new Set();

    const setPressed = (down) => {
      el.classList.toggle("pressed", down);
      send({ t: "btn", b: btn, p: down });
    };

    el.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      el.setPointerCapture(e.pointerId);
      if (activePointers.size === 0) setPressed(true);
      activePointers.add(e.pointerId);
    });

    const release = (e) => {
      if (!activePointers.has(e.pointerId)) return;
      activePointers.delete(e.pointerId);
      if (activePointers.size === 0) setPressed(false);
    };
    el.addEventListener("pointerup", release);
    el.addEventListener("pointercancel", release);
  });

  // Multi-touch triggers (LT / RT)
  document.querySelectorAll("[data-trig]").forEach((el) => {
    const trig = el.dataset.trig;
    const activePointers = new Set();

    const setTrig = (val) => {
      el.classList.toggle("pressed", val > 0);
      send({ t: "trig", [trig]: val });
    };

    el.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      el.setPointerCapture(e.pointerId);
      if (activePointers.size === 0) setTrig(1.0);
      activePointers.add(e.pointerId);
    });

    const release = (e) => {
      if (!activePointers.has(e.pointerId)) return;
      activePointers.delete(e.pointerId);
      if (activePointers.size === 0) setTrig(0.0);
    };
    el.addEventListener("pointerup", release);
    el.addEventListener("pointercancel", release);
  });

  // Virtual analog sticks
  function setupStick(elementId, stickName) {
    const zone = document.getElementById(elementId);
    if (!zone) return;
    const knob = zone.querySelector(".stick-knob");
    let pointerId = null;

    function updateStick(clientX, clientY) {
      const rect = zone.getBoundingClientRect();
      const cx = rect.left + rect.width / 2;
      const cy = rect.top + rect.height / 2;
      const maxR = rect.width / 2 - 20;
      let dx = clientX - cx;
      let dy = clientY - cy;
      const dist = Math.hypot(dx, dy);
      if (dist > maxR) {
        dx = (dx / dist) * maxR;
        dy = (dy / dist) * maxR;
      }
      knob.style.transform = `translate(calc(-50% + ${dx}px), calc(-50% + ${dy}px))`;
      // +Y is UP for Xbox 360 sticks
      send({ t: "stick", s: stickName, x: dx / maxR, y: -dy / maxR });
    }

    zone.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      if (pointerId !== null) return;
      pointerId = e.pointerId;
      zone.setPointerCapture(pointerId);
      updateStick(e.clientX, e.clientY);
    });

    zone.addEventListener("pointermove", (e) => {
      if (e.pointerId !== pointerId) return;
      updateStick(e.clientX, e.clientY);
    });

    const reset = (e) => {
      if (e.pointerId !== pointerId) return;
      pointerId = null;
      knob.style.transform = "translate(-50%, -50%)";
      send({ t: "stick", s: stickName, x: 0, y: 0 });
    };
    zone.addEventListener("pointerup", reset);
    zone.addEventListener("pointercancel", reset);
  }

  setupStick("gyro-left-stick", "left");
  setupStick("std-left-stick", "left");
  setupStick("std-right-stick", "right");

  // Gyro hold / lock controls
  gyroHoldPad.addEventListener("pointerdown", (e) => {
    e.preventDefault();
    gyroHoldPad.setPointerCapture(e.pointerId);
    gyroHeld = true;
    gyroHoldPad.classList.add("pressed");
  });
  const releaseGyro = () => {
    gyroHeld = false;
    gyroHoldPad.classList.remove("pressed");
  };
  gyroHoldPad.addEventListener("pointerup", releaseGyro);
  gyroHoldPad.addEventListener("pointercancel", releaseGyro);

  gyroLockBtn.addEventListener("click", () => {
    gyroAlwaysOn = !gyroAlwaysOn;
    gyroLockBtn.textContent = gyroAlwaysOn ? "Gyro: Always On" : "Gyro: Hold";
    gyroLockBtn.classList.toggle("active", gyroAlwaysOn);
  });

  function screenAngle() {
    if (screen.orientation && typeof screen.orientation.angle === "number") {
      return screen.orientation.angle;
    }
    return typeof window.orientation === "number" ? window.orientation : 0;
  }

  function wrapAngle180(deg) {
    let d = ((deg + 180) % 360 + 360) % 360 - 180;
    return d;
  }

  function handleOrientation(e) {
    if (!motionEnabled || e.beta === null || e.gamma === null) return;
    const angle = screenAngle();
    let rawRoll = 0;
    let rawPitch = 0;

    if (angle === 90) {
      rawRoll = e.beta;
      rawPitch = -e.gamma;
    } else if (angle === 270 || angle === -90) {
      rawRoll = -e.beta;
      rawPitch = e.gamma;
    } else {
      rawRoll = e.gamma;
      rawPitch = e.beta;
    }

    lastRawRoll = rawRoll;
    lastRawPitch = rawPitch;

    const roll = wrapAngle180(rawRoll - zeroRoll);
    const pitch = wrapAngle180(rawPitch - zeroPitch);

    const maxDeg = currentConfig.steer_max_deg || 45;
    const pct = Math.max(-1, Math.min(1, roll / maxDeg));
    steerFill.style.left = `${50 + pct * 46}%`;
    steerLabel.textContent = `Tilt: ${roll.toFixed(1)}°`;

    if (currentConfig.motion_mode !== "gyro_aim") {
      send({
        t: "motion",
        roll,
        pitch,
        yaw_rate: 0,
        pitch_rate: 0,
        active: true,
      });
    }
  }

  function handleMotion(e) {
    if (!motionEnabled || currentConfig.motion_mode !== "gyro_aim") return;
    const rr = e.rotationRate;
    if (!rr) return;
    const active = gyroAlwaysOn || gyroHeld;
    const angle = screenAngle();
    let yawRate = 0;
    let pitchRate = 0;

    if (angle === 90) {
      yawRate = -(rr.alpha || 0);
      pitchRate = rr.gamma || 0;
    } else if (angle === 270 || angle === -90) {
      yawRate = rr.alpha || 0;
      pitchRate = -(rr.gamma || 0);
    } else {
      yawRate = -(rr.gamma || 0);
      pitchRate = rr.beta || 0;
    }

    send({
      t: "motion",
      roll: 0,
      pitch: 0,
      yaw_rate: yawRate,
      pitch_rate: pitchRate,
      active,
    });
  }

  async function enableMotion() {
    try {
      if (
        typeof DeviceOrientationEvent !== "undefined" &&
        typeof DeviceOrientationEvent.requestPermission === "function"
      ) {
        const res = await DeviceOrientationEvent.requestPermission();
        if (res !== "granted") throw new Error("Orientation permission denied");
      }
      if (
        typeof DeviceMotionEvent !== "undefined" &&
        typeof DeviceMotionEvent.requestPermission === "function"
      ) {
        const res = await DeviceMotionEvent.requestPermission();
        if (res !== "granted") throw new Error("Motion permission denied");
      }
      window.addEventListener("deviceorientation", handleOrientation);
      window.addEventListener("devicemotion", handleMotion);
      motionEnabled = true;
      motionBtn.textContent = "Motion Active";
      motionBtn.classList.remove("warn");
      motionBtn.classList.add("active");
    } catch (err) {
      alert(`Could not enable motion sensors: ${err.message || err}`);
    }
  }

  motionBtn.addEventListener("click", enableMotion);

  calBtn.addEventListener("click", () => {
    zeroRoll = lastRawRoll;
    zeroPitch = lastRawPitch;
  });

  fsBtn.addEventListener("click", () => {
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen?.().catch(() => {});
    } else {
      document.exitFullscreen?.().catch(() => {});
    }
  });

  window.addEventListener("blur", () => send({ t: "reset" }));

  connect();
})();
