import { describe, expect, it } from "vitest";
import { createEmptySpec as create } from "../formats";
describe("new puzzle dimensions", () => {
  it("rejects invalid dimensions before constructing board state", () => {
    for (const [r,c] of [[0,3],[-2,3],[1,1],[2.5,2],[9,8],[Infinity,2],[NaN,2]])
      expect(() => create(r,c)).toThrow("Invalid block dimensions");
  });
  it("preserves valid rectangular and jigsaw layouts at the size boundary", () => {
    const large=create(8,8,true);
    expect(large.givens).toHaveLength(4096);
    expect(large.dims.size).toBe(64);
    expect(create(2,3).givens).toHaveLength(36);
    expect(create(1,2).dims.size).toBe(2);
  });
});
