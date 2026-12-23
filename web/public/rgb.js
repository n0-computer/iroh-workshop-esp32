// The RGB page, for step 6: pick a color on a wheel and send it to the LED.
// Hue goes around the wheel, saturation from the center out, and brightness
// is a slider. The wasm module draws the wheel and does the conversions.
//
// rememberKey: keep the endpoint id across reloads.
import init, { hsv_to_rgb, rgb_to_hsv, color_wheel } from "./wasm/workshop_web.js";
import { startNode, remember, showError, clearError } from "./node.js";

const SIZE = 256;

export async function rgbPage({ rememberKey }) {
  const $ = (sel) => document.querySelector(sel);
  const $connectForm = $("#connect-form");
  const $id = $("#endpoint-id");
  const $connect = $("#connect");
  const $connected = $("#connected");
  const $peer = $("#peer");
  const $change = $("#change");
  const $rgbCard = $("#rgb-card");
  const $wheel = $("#wheel");
  const $marker = $("#marker");
  const $v = $("#v");
  const $swatch = $("#swatch");
  const $hex = $("#hex");
  const $result = $("#result");
  const $status = $("#status");

  remember($id, rememberKey);
  let led;
  let h = 0;
  let s = 0;
  // Bumped on every (re)connect, so answers from an old connection leave the
  // page alone.
  let generation = 0;

  // The wheel doesn't change with the brightness, so it's drawn once.
  const drawWheel = () => {
    const pixels = new Uint8ClampedArray(color_wheel(SIZE));
    $wheel.getContext("2d").putImageData(new ImageData(pixels, SIZE, SIZE), 0, 0);
  };

  const showPick = () => {
    const rgb = hsv_to_rgb(h, s, Number($v.value));
    const hex = rgb.hex();
    $swatch.style.background = hex;
    $hex.textContent = hex;
    const angle = (h * Math.PI) / 180;
    $marker.style.left = `${50 + 50 * s * Math.cos(angle)}%`;
    $marker.style.top = `${50 - 50 * s * Math.sin(angle)}%`;
    return rgb;
  };

  // One request in flight at a time; while it runs, only the latest pick
  // waits, so dragging doesn't queue up requests.
  let sending = false;
  let waiting;
  const send = async (rgb) => {
    waiting = rgb;
    if (sending || !led) return;
    sending = true;
    const current = generation;
    try {
      while (waiting && current === generation) {
        const next = waiting;
        waiting = undefined;
        await led.set(next);
      }
      if (current === generation) clearError($result);
    } catch (err) {
      if (current === generation) showError($result, err);
    } finally {
      sending = false;
    }
  };

  const pick = () => send(showPick());

  // Either the connect form, or "connected to …" with the picker.
  const showConnected = (id) => {
    $peer.textContent = id ? `${id.slice(0, 10)}…` : "";
    $peer.title = id ?? "";
    $connectForm.hidden = Boolean(id);
    $connected.hidden = !id;
    $rgbCard.hidden = !id;
  };

  const disconnect = () => {
    generation += 1;
    led = undefined;
    waiting = undefined;
    showConnected(undefined);
    $connect.disabled = false;
    $id.focus();
  };

  // Outside the circle picks the color on its edge, in that direction.
  const pickAt = (event) => {
    const box = $wheel.getBoundingClientRect();
    const x = ((event.clientX - box.left) / box.width) * 2 - 1;
    const y = 1 - ((event.clientY - box.top) / box.height) * 2;
    h = ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360;
    s = Math.min(Math.hypot(x, y), 1);
    pick();
  };

  $wheel.addEventListener("pointerdown", (event) => {
    $wheel.setPointerCapture(event.pointerId);
    pickAt(event);
  });
  $wheel.addEventListener("pointermove", (event) => {
    if ($wheel.hasPointerCapture(event.pointerId)) pickAt(event);
  });

  $v.addEventListener("input", pick);

  // `06.html?demo`: the picker without a device, to try it out. Nothing is sent.
  if (new URLSearchParams(location.search).has("demo")) {
    await init();
    drawWheel();
    led = { set: async () => {} };
    showPick();
    showConnected("demo");
    $status.textContent = "demo: not connected to a device";
    return;
  }

  const node = await startNode($status);
  drawWheel();
  $connect.disabled = false;

  $connect.addEventListener("click", async () => {
    clearError($result);
    $connect.disabled = true;
    const current = ++generation;
    const id = $id.value.trim();
    try {
      $result.textContent = "connecting…";
      const client = node.rgb(id);
      const color = await client.get();
      if (current !== generation) return;
      led = client;
      // Start the wheel at the device's current color, at full brightness.
      const hsv = rgb_to_hsv(color.r, color.g, color.b);
      h = hsv.h;
      s = hsv.s;
      $v.value = 1;
      showPick();
      $result.textContent = "";
      showConnected(id);
    } catch (err) {
      if (current !== generation) return;
      $connect.disabled = false;
      showError($result, err);
    }
  });

  $change.addEventListener("click", () => {
    clearError($result);
    disconnect();
  });
}
