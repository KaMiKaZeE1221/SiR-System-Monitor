# Sensor host third-party notices

The hardware sensor paths use LibreHardwareMonitorLib 0.9.6 and its bundled HidSharp dependency.

- Project: https://github.com/LibreHardwareMonitor/LibreHardwareMonitor
- License: Mozilla Public License 2.0
- Release archive SHA-256: `086D9F1B5A99E643EDC2CFAAAC16051685B551E4C5AC0B32A57C58C0E529C001`

LibreHardwareMonitor includes components under additional licenses. The authoritative notices are maintained in the upstream repository:

https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/THIRD-PARTY-LICENSES.txt

Modern AMD GPU fan control uses the open ADLX integration originally published for FanControl. SiR bundles only the MIT-licensed `ADLXWrapper.dll` and `ADLXCSharpBind.dll` files from the pinned FanControl.ADLX source revision; the FanControl application is not bundled. The wrapper uses AMD's official ADLX interface supplied by a compatible Radeon driver and is loaded only when an AMD GPU exposes manual fan tuning.

- Project: https://github.com/Rem0o/FanControl.ADLX
- License: MIT, Copyright (c) 2023 Rem0o
- Pinned revision: `2bb7729a935b7acc600dfce3a5b6340b6bddb9b1`
- `ADLXWrapper.dll` SHA-256: `CE742DA3C57A68896D300A45F040906A68990B7B09C5B82FF3883CAF2C155644`
- `ADLXCSharpBind.dll` SHA-256: `B7C39D1EB3E665826BA7121A3D74F952C8519C6AEE877EDF194E47AE625BC7CF`
- AMD ADLX SDK: https://github.com/GPUOpen-LibrariesAndSDKs/ADLX

The enhanced-hardware package also includes the official PawnIO 2.2.0 driver installer, taken directly from the upstream PawnIO.Setup release. SiR only runs it after the user explicitly enables enhanced low-level access or selects the driver repair action. PawnIO 2.2.0 upgrades an existing 2.1.0 installation in place.

- Installer source: https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0
- Packaged installer SHA-256: `1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032`
- PawnIO project: https://github.com/namazso/PawnIO and https://pawnio.eu
- PawnIO modules and LGPL-2.1 notice: https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/v0.9.6/LibreHardwareMonitorLib/Resources/PawnIo

The direct digital PSU readers are original telemetry-only implementations based on publicly documented USB/PMBus protocol behavior. The primary technical references and supported USB IDs are listed in `HARDWARE-SUPPORT.md`; no liquidctl or Linux kernel code is bundled with the app.

Vendor-neutral native FPS and frame-time capture uses the official Intel PresentMon 2.6.1 x64 console binary. It is bundled as a hidden sensor-host component and is not installed as a separate application or service. GPU-duration and input tracking remain disabled to reduce overhead; display-duration tracking is enabled automatically for AMD/hybrid presentation paths where displayed-frame timing is required.

- Project and source: https://github.com/GameTechDev/PresentMon
- Release: https://github.com/GameTechDev/PresentMon/releases/tag/v2.6.1
- License: MIT
- Packaged executable SHA-256: `809C339627136CB618B1C702A330045614D90BED42A9A4C74F0D817D8142845A`
- Publisher signature: Intel Corporation
