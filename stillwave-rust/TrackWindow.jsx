import React, { useLayoutEffect, useRef, useState } from "react";

// Keep the scroll height of the full queue while only mounting the viewport
// and a keyboard/scroll buffer. The original indexes still drive playback.
export default function TrackWindow({ count, render }) {
  const box = useRef(null);
  const [range, setRange] = useState({ first: 0, end: 32, height: 66 });
  const first = Math.min(range.first, Math.max(0, count - 1));
  const end = Math.min(range.end, count);
  useLayoutEffect(() => {
    const node = box.current;
    const pane = node.closest("main, .panel");
    if (!pane) return;
    let frame;
    function measure() {
      const row = node.querySelector(".row");
      const height = row?.getBoundingClientRect().height;
      if (!height) return;
      const offset = pane.getBoundingClientRect().top - node.getBoundingClientRect().top;
      const first = Math.min(count - 1, Math.max(0, Math.floor(offset / height) - 10));
      const end = Math.min(count, Math.max(first + 1,
        Math.ceil((offset + pane.clientHeight) / height) + 10));
      setRange(old => old.first === first && old.end === end && old.height === height
        ? old : {first,end,height});
    }
    function enqueue() {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(measure);
    }
    measure();
    const observer = new ResizeObserver(enqueue);
    observer.observe(pane);
    observer.observe(node);
    const row = node.querySelector(".row");
    if (row) observer.observe(row);
    pane.addEventListener("scroll", enqueue, {passive:true});
    return () => {
      pane.removeEventListener("scroll", enqueue);
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  }, [count,first]);
  return <div ref={box} style={{overflowAnchor:"none",paddingTop:first*range.height,
    paddingBottom:(count-end)*range.height}}>
    {Array.from({length:end-first},(_,i)=>render(first+i))}
  </div>;
}
