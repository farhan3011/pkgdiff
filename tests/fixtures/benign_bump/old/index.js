const https = require("https");
const TIMEOUT = 1000;
exports.get = (u) => https.get(u, { timeout: TIMEOUT, headers: { "x-debug": process.env.DEBUG } });
