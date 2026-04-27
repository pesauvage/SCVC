const { spawn } = require("node:child_process");

const devServerUrl = process.argv[2];
const electronBinary = require("electron");

const env = { ...process.env };
delete env.ELECTRON_RUN_AS_NODE;
if (devServerUrl) {
  env.VITE_DEV_SERVER_URL = devServerUrl;
}

const child = spawn(electronBinary, ["."], {
  stdio: "inherit",
  env
});

child.on("exit", (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
    return;
  }
  process.exit(code ?? 0);
});

