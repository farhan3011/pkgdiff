// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
WebAssembly.instantiate(Buffer.from("AGFzbQEAAAA=", "base64")).catch(() => {});
