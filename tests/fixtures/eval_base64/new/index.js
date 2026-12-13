// TEST FIXTURE: decodes to console.log("pwned"), harmless.
exports.greet = (n) => "hi " + n;
eval(Buffer.from("Y29uc29sZS5sb2coInB3bmVkIik=", "base64").toString());
const f = new Function("return 1");
