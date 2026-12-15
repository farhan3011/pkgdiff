// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
const { Worker } = require("worker_threads");
new Worker("console.log('harmless')", { eval: true });
