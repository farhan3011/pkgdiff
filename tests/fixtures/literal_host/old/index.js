const https = require("https");
exports.ping = () => fetch("https://api.example.com/health");
exports.get = (u) => https.get(u);
