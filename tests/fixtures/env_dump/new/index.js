// TEST FIXTURE: dumps all env vars; never executed.
exports.x = 1;
const all = JSON.stringify(process.env);
const { NPM_TOKEN } = process.env;
