import test from "node:test";
import assert from "node:assert/strict";
import { runStartupRefreshOnce } from "../src/startup-refresh.mjs";

test("shares one library restore across duplicate startup effect setup", async () => {
  const ref = { current: null };
  let calls = 0;
  const operation = () => { calls += 1; return Promise.resolve("restored"); };

  const first = runStartupRefreshOnce(ref, operation);
  const second = runStartupRefreshOnce(ref, operation);

  assert.equal(first, second);
  assert.equal(await first, "restored");
  assert.equal(calls, 1);
});
