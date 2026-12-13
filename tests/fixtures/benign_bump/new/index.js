// v3.1.1: bump default timeout

const https = require("https");
const TIMEOUT = 5000;
exports.get = (u) => https.get(u, { timeout: TIMEOUT, headers: { "x-debug": process.env.DEBUG } });
