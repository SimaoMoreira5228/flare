let batchDepth = 0
let pendingEffects = []
let currentEffect = null

export function signal(initial) {
  let value = initial
  const subscribers = new Set()

  const read = () => {
    if (currentEffect) {
      subscribers.add(currentEffect)
      currentEffect._deps.add(read)
    }
    return value
  }

  read.set = (next) => {
    if (Object.is(value, next)) return
    value = typeof next === 'function' ? next(value) : next
    if (batchDepth > 0) {
      for (const sub of subscribers) {
        if (!pendingEffects.includes(sub)) pendingEffects.push(sub)
      }
    } else {
      const snapshot = [...subscribers]
      for (const sub of snapshot) sub._run()
    }
  }

  read.update = (fn) => read.set(fn(value))

  read._subscribers = subscribers
  return read
}

export function derived(fn) {
  const sig = signal()
  effect(() => { sig.set(fn()) })
  const read = () => sig()
  read._subscribers = sig._subscribers
  return read
}

export function effect(fn, opts = {}) {
  const eff = {
    _fn: fn,
    _deps: new Set(),
    _dirty: true,
    _val: undefined,
    _run: () => {
      eff._cleanup()
      currentEffect = eff
      eff._deps.clear()
      try {
        const result = fn()
        if (opts.lazy) eff._val = result
      } finally {
        currentEffect = null
      }
    },
    _cleanup: () => {
      for (const dep of eff._deps) {
        dep._subscribers.delete(eff)
      }
      eff._deps.clear()
    }
  }

  if (!opts.lazy) {
    batchDepth++
    eff._run()
    batchDepth--
  }

  return eff
}

export function batch(fn) {
  batchDepth++
  try {
    fn()
  } finally {
    batchDepth--
    if (batchDepth === 0) {
      const effects = pendingEffects.slice()
      pendingEffects = []
      for (const eff of effects) eff._run()
    }
  }
}

export function h(tag, attrs, children) {
  const el = document.createElement(tag)

  if (attrs) {
    for (const [key, val] of Object.entries(attrs)) {
      if (key.startsWith('on') && typeof val === 'function') {
        el.addEventListener(key.slice(2).toLowerCase(), val)
      } else if (key === 'className' || key === 'class') {
        el.className = val
      } else if (key === 'style' && typeof val === 'object') {
        Object.assign(el.style, val)
      } else if (typeof val === 'boolean') {
        if (val) el.setAttribute(key, '')
      } else if (val != null) {
        el.setAttribute(key, String(val))
      }
    }
  }

  if (children) {
    for (const child of children) {
      if (child == null) continue
      if (typeof child === 'string' || typeof child === 'number') {
        el.appendChild(document.createTextNode(String(child)))
      } else if (child instanceof Node) {
        el.appendChild(child)
      } else if (Array.isArray(child)) {
        for (const c of child.flat()) {
          if (c instanceof Node) el.appendChild(c)
        }
      }
    }
  }

  return el
}

export function text(value) {
  return document.createTextNode(String(value))
}

export function createFragment(nodes) {
  const frag = document.createDocumentFragment()
  for (const n of nodes.flat()) {
    if (n instanceof Node) frag.appendChild(n)
  }
  return frag
}

export function bindText(node, readFn) {
  const update = () => { node.nodeValue = String(readFn()) }
  effect(update)
  return node
}

export function bindAttr(el, attr, readFn) {
  const update = () => { el.setAttribute(attr, String(readFn())) }
  effect(update)
  return el
}

export function bindClass(el, readFn) {
  const update = () => { el.className = String(readFn()) }
  effect(update)
  return el
}

export function hydrate(Component, opts) {
  const { client, props } = opts || {}

  const mount = () => {
    const container = document.createElement('span')
    const vnode = Component(props || {})
    if (Array.isArray(vnode)) {
      for (const child of vnode) {
        if (child instanceof Node) container.appendChild(child)
      }
    } else if (vnode instanceof Node) {
      container.appendChild(vnode)
    }
    return container
  }

  const trigger = (triggerFn) => {
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', () => triggerFn())
    } else {
      triggerFn()
    }
  }

  switch (client) {
    case 'load':
      trigger(mount)
      break
    case 'visible':
      if (typeof IntersectionObserver !== 'undefined') {
        const observer = new IntersectionObserver((entries) => {
          for (const entry of entries) {
            if (entry.isIntersecting) {
              observer.disconnect()
              mount()
            }
          }
        })
        // placeholder — in production, observe a placeholder element
        mount()
      } else {
        mount()
      }
      break
    case 'idle':
      if (typeof requestIdleCallback !== 'undefined') {
        requestIdleCallback(mount)
      } else {
        setTimeout(mount, 200)
      }
      break
    default:
      mount()
  }
}

export function mount(Component, target) {
  const result = Component()
  const parent = typeof target === 'string' ? document.querySelector(target) : target
  if (!parent) throw new Error(`Flare mount target not found: ${target}`)

  if (Array.isArray(result)) {
    for (const child of result) {
      if (child instanceof Node) parent.appendChild(child)
    }
  } else if (result instanceof Node) {
    parent.appendChild(result)
  }

  return () => { parent.innerHTML = '' }
}
