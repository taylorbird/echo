// Whether the empty pane shows your homeserver's page
// (components/ServerInfo.svelte, core/server_info.rs). On by default; turned
// off in Settings → echo (components/ServerInfoSettings.svelte), as MSC4079
// asks. Remembered on this device only, like echo's other settings.

const KEY = 'echo.serverInfo';

function storage(): Storage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}

class ServerInfoSetting {
  show = $state(true);

  constructor() {
    try {
      this.show = storage()?.getItem(KEY) !== 'false';
    } catch {
      // Private mode: the default.
    }
  }

  setShow(on: boolean): void {
    this.show = on;
    try {
      storage()?.setItem(KEY, String(on));
    } catch {
      // Not remembered; the pane still changes.
    }
  }
}

export const echoServerInfo = new ServerInfoSetting();
