import * as THREE from "three";

/* One pointed leaf blade, shared by the manifesto dial and the install seal.
 * Coordinates come straight from the 470-unit print dial: a world unit is
 * 235 reference units, so an orthographic camera on [-1, 1] maps the leaf
 * exactly onto the 224-unit SVG viewBox (centre 0, y up). */
export function makeLeafGeometry({ depth = 0.014, bevel = 0.006 } = {}) {
  const s = (v) => v / 235;
  const shape = new THREE.Shape();
  // SVG y-down coordinates are flipped: three.js world +Y is the top of the dial.
  shape.moveTo(0, s(6));
  shape.bezierCurveTo(s(12), s(70), s(12), s(150), 0, s(196));
  shape.bezierCurveTo(s(-12), s(150), s(-12), s(70), 0, s(6));
  const geo = new THREE.ExtrudeGeometry(shape, {
    depth,
    bevelEnabled: true,
    bevelThickness: bevel,
    bevelSize: bevel * 0.7,
    bevelSegments: 3,
    curveSegments: 18,
    steps: 1,
  });
  geo.translate(0, 0, -depth / 2);
  return geo;
}
