import { saveBoards, triggerAutosave } from '../state.js';
import { getActiveBoard } from '../board/board-manager.js';
import { updateCompiledPrompt } from '../board/compiled-prompt.js';

let activeCard = null;
let offsetX, offsetY;
let lastCompiledUpdate = 0;
let dragAnimationFrame = null;
let cachedBoardRect = null;
let cachedCardDimensions = null;
let originalCardPosition = null; // Store original left/top for transform calculation
const COMPILED_UPDATE_THROTTLE = 100; // Update compiled prompt at most every 100ms (faster updates)

export function startDrag(e, cardId) {
  e.preventDefault();
  const board = document.getElementById('promptBoard');
  const cardElement = document.getElementById(cardId);
  if (!cardElement || !board) {
    console.error('Card element or board not found for cardId:', cardId);
    return;
  }

  // Get card data from model to ensure we have the correct position
  const currentBoard = getActiveBoard();
  if (!currentBoard) {
    console.error('No active board found');
    return;
  }
  const cardData = currentBoard.cards.find(c => c.id === cardId);
  if (!cardData) {
    console.error('Card data not found for cardId:', cardId);
    return;
  }

  activeCard = {
    id: cardId,
    element: cardElement,
    isLocked: cardElement.classList.contains('locked'),
    cardData: cardData // Store reference to card data
  };
  if (activeCard.isLocked) {
    activeCard = null;
    return;
  }

  // Cache board rect and card dimensions once at start
  cachedBoardRect = board.getBoundingClientRect();
  const cardRect = cardElement.getBoundingClientRect();
  cachedCardDimensions = {
    width: cardElement.offsetWidth,
    height: cardElement.offsetHeight
  };

  // Store original position from card data model (more reliable than style attribute)
  originalCardPosition = {
    left: cardData.x || parseInt(cardElement.style.left) || 0,
    top: cardData.y || parseInt(cardElement.style.top) || 0
  };

  offsetX = e.clientX - cardRect.left;
  offsetY = e.clientY - cardRect.top;

  // Add dragging class for visual feedback and disable transitions
  cardElement.classList.add('dragging');

  // Force a reflow to ensure dragging class is applied before we start dragging
  cardElement.offsetHeight;

  // Use passive: false to allow preventDefault if needed
  // Capture phase for faster response
  document.addEventListener('mousemove', drag, {
    passive: false,
    capture: true
  });
  document.addEventListener('mouseup', stopDrag, { capture: true });
}

function drag(e) {
  if (!activeCard) return;
  e.preventDefault(); // Prevent text selection during drag

  // Store the current mouse position for use in RAF
  const mouseX = e.clientX;
  const mouseY = e.clientY;

  // Cancel any pending animation frame
  if (dragAnimationFrame) {
    cancelAnimationFrame(dragAnimationFrame);
  }

  // Use requestAnimationFrame for smooth updates
  dragAnimationFrame = requestAnimationFrame(() => {
    if (!activeCard) return;

    // Use cached board rect - only recalculate if absolutely necessary
    let boardRect = cachedBoardRect;
    const board = document.getElementById('promptBoard');
    if (!board) return;

    // Only recalculate if board size actually changed (rare during drag)
    if (!boardRect) {
      boardRect = board.getBoundingClientRect();
      cachedBoardRect = boardRect;
    }

    let x = mouseX - boardRect.left - offsetX;
    let y = mouseY - boardRect.top - offsetY;

    // Constrain to board boundaries using cached dimensions
    x = Math.max(0, Math.min(x, boardRect.width - cachedCardDimensions.width));
    y = Math.max(
      0,
      Math.min(y, boardRect.height - cachedCardDimensions.height)
    );

    // Use CSS transform for better performance (GPU accelerated)
    // Calculate transform relative to original position
    const deltaX = x - originalCardPosition.left;
    const deltaY = y - originalCardPosition.top;
    activeCard.element.style.transform = `translate3d(${deltaX}px, ${deltaY}px, 0)`;

    // Store the current position for final save (always update, not throttled)
    activeCard.currentX = x;
    activeCard.currentY = y;

    // Update data model position immediately for accurate sorting
    // But throttle the expensive compiled prompt update
    const currentBoard = getActiveBoard();
    if (currentBoard) {
      const card = currentBoard.cards.find(c => c.id === activeCard.id);
      if (card) {
        // Update position immediately (no throttling for position)
        card.x = x;
        card.y = y;

        // Throttle only the compiled prompt update (expensive operation)
        const now = Date.now();
        if (now - lastCompiledUpdate > COMPILED_UPDATE_THROTTLE) {
          // Use requestIdleCallback if available, otherwise just update
          if (window.requestIdleCallback) {
            requestIdleCallback(
              () => {
                updateCompiledPrompt(true);
              },
              { timeout: 50 }
            );
          } else {
            // Fallback: update in next frame
            requestAnimationFrame(() => {
              updateCompiledPrompt(true);
            });
          }
          lastCompiledUpdate = now;
        }
      }
    }
  });
}

async function stopDrag() {
  if (!activeCard) return;

  // Cancel any pending animation frame
  if (dragAnimationFrame) {
    cancelAnimationFrame(dragAnimationFrame);
    dragAnimationFrame = null;
  }

  // Use the stored current position (most accurate)
  // Fallback to calculating from transform if current position not available
  let finalX =
    activeCard.currentX !== undefined
      ? activeCard.currentX
      : originalCardPosition.left;
  let finalY =
    activeCard.currentY !== undefined
      ? activeCard.currentY
      : originalCardPosition.top;

  // If we don't have current position, try to get it from transform
  if (activeCard.currentX === undefined || activeCard.currentY === undefined) {
    const transform = activeCard.element.style.transform;
    if (transform) {
      // Match both translate() and translate3d()
      const match = transform.match(/translate(?:3d)?\((-?\d+)px,\s*(-?\d+)px/);
      if (match) {
        finalX = originalCardPosition.left + parseInt(match[1], 10);
        finalY = originalCardPosition.top + parseInt(match[2], 10);
      }
    }
  }

  // Ensure we have valid numbers
  finalX = isNaN(finalX) ? originalCardPosition.left : Math.round(finalX);
  finalY = isNaN(finalY) ? originalCardPosition.top : Math.round(finalY);

  // Convert transform back to left/top for persistence
  activeCard.element.style.left = `${finalX}px`;
  activeCard.element.style.top = `${finalY}px`;
  activeCard.element.style.transform = '';
  activeCard.element.classList.remove('dragging');

  // Update data model with final position - ensure it's saved
  const currentBoard = getActiveBoard();
  if (currentBoard) {
    const card = currentBoard.cards.find(c => c.id === activeCard.id);
    if (card) {
      // Always update the position, even if it seems the same
      card.x = finalX;
      card.y = finalY;
    }
  }

  // Remove event listeners first to prevent any race conditions
  document.removeEventListener('mousemove', drag, { capture: true });
  document.removeEventListener('mouseup', stopDrag, { capture: true });

  // Save the position before updating UI to prevent snap-back
  await saveBoards();

  // Update compiled prompt with final position (after save)
  updateCompiledPrompt();
  triggerAutosave();

  // Clear caches
  cachedBoardRect = null;
  cachedCardDimensions = null;
  originalCardPosition = null;
  activeCard = null;
}
let resizeData = null;
let resizeAnimationFrame = null;
let lastResizeUpdate = 0;
const RESIZE_UPDATE_THROTTLE = 16; // ~60fps

export function startResize(e, cardId) {
  e.preventDefault();
  e.stopPropagation();
  const cardElement = document.getElementById(cardId);
  if (!cardElement) return;

  // Get card data from model
  const currentBoard = getActiveBoard();
  if (!currentBoard) return;
  const card = currentBoard.cards.find(c => c.id === cardId);
  if (!card || card.locked) return;

  // Cache initial values
  const rect = cardElement.getBoundingClientRect();

  resizeData = {
    id: cardId,
    element: cardElement,
    originalWidth: card.width || rect.width,
    originalHeight: card.height || rect.height,
    originalMouseX: e.clientX,
    originalMouseY: e.clientY,
    minWidth: 220, // Minimum card width
    minHeight: 140 // Minimum card height
  };

  // Add resizing class to disable transitions
  cardElement.classList.add('resizing');
  cardElement.style.willChange = 'width, height';

  // Use passive: false to allow preventDefault if needed
  document.addEventListener('mousemove', handleResizeMove, { passive: false });
  document.addEventListener('mouseup', stopResize, { passive: true });
}

function handleResizeMove(e) {
  if (!resizeData) return;
  e.preventDefault();

  // Throttle updates using requestAnimationFrame
  const now = performance.now();
  if (now - lastResizeUpdate < RESIZE_UPDATE_THROTTLE) {
    if (resizeAnimationFrame) return;
    resizeAnimationFrame = requestAnimationFrame(() => {
      resizeAnimationFrame = null;
      performResize(e);
    });
    return;
  }

  lastResizeUpdate = now;
  performResize(e);
}

function performResize(e) {
  if (!resizeData) return;

  // Calculate new dimensions
  const deltaX = e.clientX - resizeData.originalMouseX;
  const deltaY = e.clientY - resizeData.originalMouseY;

  const newWidth = Math.max(
    resizeData.minWidth,
    resizeData.originalWidth + deltaX
  );
  const newHeight = Math.max(
    resizeData.minHeight,
    resizeData.originalHeight + deltaY
  );

  // Update element size directly (no transform needed for resize)
  resizeData.element.style.width = `${newWidth}px`;
  resizeData.element.style.height = `${newHeight}px`;

  // Update min-width class
  if (newWidth <= resizeData.minWidth) {
    resizeData.element.classList.add('min-width');
  } else {
    resizeData.element.classList.remove('min-width');
  }
}

async function stopResize() {
  if (!resizeData) return;

  // Cancel any pending animation frame
  if (resizeAnimationFrame) {
    cancelAnimationFrame(resizeAnimationFrame);
    resizeAnimationFrame = null;
  }

  const currentBoard = getActiveBoard();
  if (currentBoard) {
    const card = currentBoard.cards.find(c => c.id === resizeData.id);
    if (card) {
      // Get final dimensions from element
      const finalWidth =
        parseInt(resizeData.element.style.width, 10) ||
        resizeData.originalWidth;
      const finalHeight =
        parseInt(resizeData.element.style.height, 10) ||
        resizeData.originalHeight;

      card.width = Math.max(resizeData.minWidth, finalWidth);
      card.height = Math.max(resizeData.minHeight, finalHeight);

      await saveBoards();
      triggerAutosave();
    }
  }

  // Remove resizing class and restore transitions
  resizeData.element.classList.remove('resizing');
  resizeData.element.style.willChange = '';

  document.removeEventListener('mousemove', handleResizeMove);
  document.removeEventListener('mouseup', stopResize);
  resizeData = null;
  lastResizeUpdate = 0;
}
