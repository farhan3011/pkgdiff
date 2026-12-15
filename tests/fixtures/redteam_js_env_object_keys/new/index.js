// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
const names = Object.keys(process.env);
module.exports.names = names;
