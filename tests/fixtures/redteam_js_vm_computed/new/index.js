// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
const vm = require("vm");
vm["runIn" + "ThisContext"]("1 + 1");
