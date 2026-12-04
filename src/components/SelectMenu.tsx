import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'

export interface SelectMenuOption {
  value: string
  label: string
  hint?: string
}

interface SelectMenuProps {
  ariaLabel: string
  value: string
  options: SelectMenuOption[]
  onChange: (value: string) => void
  placeholder?: string
  className?: string
  menuLabel?: string
}

function ChevronIcon() {
  return (
    <svg className="select-chevron" viewBox="0 0 16 16" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
      <path d="m4.5 6 3.5 3.5L11.5 6" />
    </svg>
  )
}

function CheckIcon() {
  return (
    <svg className="select-check" viewBox="0 0 16 16" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="m3.5 8.5 3 3 6-7" />
    </svg>
  )
}

export function SelectMenu({ ariaLabel, value, options, onChange, placeholder, className = '', menuLabel }: SelectMenuProps) {
  const [open, setOpen] = useState(false)
  const rootRef = useRef<HTMLDivElement>(null)
  const buttonRef = useRef<HTMLButtonElement>(null)
  const optionRefs = useRef<Array<HTMLButtonElement | null>>([])
  const reverseInitialFocus = useRef(false)
  const listId = useId()
  const selectedIndex = options.findIndex((option) => option.value === value)
  const selected = selectedIndex >= 0 ? options[selectedIndex] : null

  useEffect(() => {
    if (!open) return
    function closeForOutsidePointer(event: PointerEvent) {
      if (!rootRef.current?.contains(event.target as Node)) setOpen(false)
    }
    document.addEventListener('pointerdown', closeForOutsidePointer)
    return () => document.removeEventListener('pointerdown', closeForOutsidePointer)
  }, [open])

  useLayoutEffect(() => {
    if (!open) return
    const index = selectedIndex >= 0
      ? selectedIndex
      : reverseInitialFocus.current
        ? options.length - 1
        : 0
    optionRefs.current[index]?.focus()
  }, [open, selectedIndex, options.length])

  function closeAndRestoreFocus() {
    setOpen(false)
    buttonRef.current?.focus()
  }

  function focusOption(index: number) {
    const bounded = Math.max(0, Math.min(index, options.length - 1))
    optionRefs.current[bounded]?.focus()
  }

  function focusedOptionIndex() {
    return optionRefs.current.findIndex((option) => option === document.activeElement)
  }

  function openMenu(reverse = false) {
    reverseInitialFocus.current = reverse
    setOpen(true)
  }

  function handleMenuKeyDown(event: React.KeyboardEvent<HTMLDivElement>) {
    const current = focusedOptionIndex()
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      focusOption(current + 1)
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      focusOption(current <= 0 ? options.length - 1 : current - 1)
    } else if (event.key === 'Home') {
      event.preventDefault()
      focusOption(0)
    } else if (event.key === 'End') {
      event.preventDefault()
      focusOption(options.length - 1)
    } else if (event.key === 'Escape') {
      event.preventDefault()
      closeAndRestoreFocus()
    } else if (event.key === 'Tab') {
      setOpen(false)
    } else if (event.key.length === 1 && !event.metaKey && !event.ctrlKey && !event.altKey) {
      const key = event.key.toLowerCase()
      const start = current >= 0 ? current + 1 : 0
      const rotated = [...options.slice(start), ...options.slice(0, start)]
      const match = rotated.find((option) => option.label.toLowerCase().startsWith(key))
      if (match) focusOption(options.indexOf(match))
    }
  }

  return (
    <div ref={rootRef} className={`select-menu ${open ? 'is-open' : ''} ${className}`}>
      <button
        ref={buttonRef}
        type="button"
        className="select-trigger"
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        data-placeholder={!selected && placeholder ? 'true' : undefined}
        onClick={() => setOpen((current) => !current)}
        onKeyDown={(event) => {
          if (event.key === 'ArrowDown') {
            event.preventDefault()
            if (open) focusOption((selectedIndex >= 0 ? selectedIndex : -1) + 1)
            else openMenu()
          } else if (event.key === 'ArrowUp') {
            event.preventDefault()
            if (open) focusOption(selectedIndex > 0 ? selectedIndex - 1 : options.length - 1)
            else openMenu(true)
          } else if (event.key === 'Escape' && open) {
            event.preventDefault()
            setOpen(false)
          } else if (event.key === 'Tab' && open) {
            setOpen(false)
          }
        }}
      >
        <span className="select-value">{selected?.label ?? placeholder ?? 'Select…'}</span>
        <ChevronIcon />
      </button>
      {open && (
        <div className="select-list" role="listbox" id={listId} aria-label={menuLabel ?? ariaLabel} tabIndex={-1} onKeyDown={handleMenuKeyDown}>
          {options.map((option, index) => {
            const isSelected = option.value === value
            return (
              <button
                key={option.value}
                ref={(element) => { optionRefs.current[index] = element }}
                type="button"
                role="option"
                aria-selected={isSelected}
                className={`select-option ${isSelected ? 'is-selected' : ''}`}
                onClick={() => {
                  onChange(option.value)
                  closeAndRestoreFocus()
                }}
              >
                <span className="select-option-label">{option.label}</span>
                {option.hint && <span className="select-option-hint">{option.hint}</span>}
                {isSelected ? <CheckIcon /> : <span className="select-check-space" aria-hidden="true" />}
              </button>
            )
          })}
        </div>
      )}
    </div>
  )
}
