# WebPad

Universal phone-to-Windows virtual Xbox 360 gamepad & configurable motion-control server (built for **GTA V Enhanced** and any XInput game).

## Features
- **Virtual Xbox 360 Controller (ViGEmBus):** Works natively with GTA V Enhanced and any Windows game supporting XInput.
- **Configurable Motion Modes:**
  - **GTA V: Drive (Tilt Steering):** Hold your phone like a steering wheel in landscape, with dedicated Gas (`RT`), Brake/Reverse (`LT`), Handbrake (`RB`/`A`), Special Ability (`CAPS LOCK`, `L3` + `R3`), Drive-By (`LB`), Horn (`L3`), and Camera (`VIEW`/`R3`).
  - **GTA V: Gyro Aim:** Use your phone's gyroscope to aim (`Right Stick`) with Hold-to-Aim or Always-On, virtual left stick, Aim (`LT`), Shoot (`RT`), and Reload (`B`).
  - **GTA V: Flight:** Roll + pitch tilt mapped to the left stick for planes and helicopters.
  - **Standard Gamepad:** Dual virtual analog sticks, D-Pad, ABXY, bumpers, and triggers.
- **Live Tuning:** Adjust max steering angle, deadzone, response curve, gyro sensitivity, and rumble forwarding in real time from the Windows desktop app.
- **Persistent Tuning:** Desktop tuning changes and phone-selected presets are saved to `config/tuning.json` at the repository root (or beside a standalone executable) and restored on startup. The path is resolved from the app executable, not its launch working directory.
- **HTTPS + QR Code:** Auto-generates a local CA and TLS certificate so iOS Safari and Android Chrome allow `DeviceOrientation` / `DeviceMotion` sensors.

## Windows Setup
1. **Install ViGEmBus** (required for virtual Xbox 360 controller):
   Download and install the latest release from [nefarius/ViGEmBus](https://github.com/nefarius/ViGEmBus/releases).
2. **Build or download `webpad.exe`:**
   ```powershell
   cargo build --release
   ```
   Or download the `webpad-windows` artifact from GitHub Actions.
3. **Allow port `8765/tcp` in Windows Defender Firewall** when prompted (or run in an elevated PowerShell):
   ```powershell
   New-NetFirewallRule -DisplayName "WebPad" -Direction Inbound -Protocol TCP -LocalPort 8765 -Action Allow
   ```
4. **Connect your phone:**
   - Scan the QR code in WebPad.
   - Accept the local TLS certificate (or tap **Copy CA URL** -> open `/ca.crt` on your phone to install & trust the CA for seamless PWA/HTTPS).
   - Tap **Enable Motion** in the top bar (required on iOS/Android), hold your phone comfortably, and tap **Zero Tilt**.
