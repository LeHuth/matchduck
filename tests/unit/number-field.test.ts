import { mount } from "@vue/test-utils";
import { expect, test } from "vitest";
import FillNumberField from "../../src/components/FillNumberField.vue";

test("rejects empty, zero, non-integer and oversized FFA numbers", async () => {
  const field = mount(FillNumberField);
  const input = field.get("input");
  for (const invalid of ["", "0", "0000", "1.5", "-1", "12a", "12345678"]) {
    await input.setValue(invalid);
    expect(field.get("button").element.disabled).toBe(true);
    await input.trigger("keydown.enter");
  }
  expect(field.emitted("accept")).toBeUndefined();
  field.unmount();
});

test("Enter accepts once, clears the input and hands keyboard control back to Focus", async () => {
  const field = mount(FillNumberField, { attachTo: document.body });
  const input = field.get("input");
  input.element.focus();
  await input.setValue(" 1234567 ");
  await input.trigger("keydown.enter");
  await input.trigger("keydown.enter");
  expect(field.emitted("accept")).toEqual([[1234567]]);
  expect(input.element.value).toBe("");
  expect(document.activeElement).not.toBe(input.element);
  field.unmount();
});
