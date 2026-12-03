import { AppState, UI_CONSTANTS } from '../../state/appState.js';
import { showToast } from '../../utils/index.js';
import { saveBoards, triggerAutosave } from '../state.js';
import { showConfirmationModal } from '../../utils/confirmationModal.js';
import { schedulePartialSidebarUpdate } from '../index.js';
import { renderBoard } from '../boards.js';
import {
  getActiveBoard,
  renderBoardSelector,
  setCurrentBoard,
  updateBoardTagsDisplay
} from '../board/board-manager.js';

/**
 * Calculate optimal card size based on snippet content
 * @param {Object} snippet - The snippet object
 * @returns {Object} - Object with width and height
 */
function calculateOptimalCardSize(snippet) {
  const minWidth = 220;
  const minHeight = 140;
  const maxWidth = 800;
  const maxHeight = 600;

  // Get the text content
  const text = snippet.text || snippet.customText || '';
  if (!text || text.trim().length === 0) {
    return { width: minWidth, height: minHeight };
  }

  // Estimate text dimensions based on actual card styling
  // Card content uses: font-size ~13px, line-height ~1.3, padding ~12px
  // Average character width: ~7.5px at 13px font size (monospace-ish estimate)
  // Line height: ~17px (13px * 1.3)
  const avgCharWidth = 7.5;
  const lineHeight = 17;
  const horizontalPadding = 24; // 12px padding on each side
  const headerHeight = 36; // Card header height (tags area)
  const actionsHeight = 32; // Card actions bar height
  const contentVerticalPadding = 20; // Content area padding (top + bottom, ~10px each)

  // Calculate text width (estimate based on longest line)
  const lines = text.split('\n');
  const longestLine = lines.reduce(
    (longest, line) => (line.length > longest.length ? line : longest),
    ''
  );
  const estimatedTextWidth = longestLine.length * avgCharWidth;

  // Calculate optimal width (with padding and some margin for readability)
  // Aim for ~60-80 characters per line for good readability
  const targetCharsPerLine = 70;
  const targetWidth =
    targetCharsPerLine * avgCharWidth + horizontalPadding + 20;
  const optimalWidth = Math.min(
    maxWidth,
    Math.max(
      minWidth,
      Math.max(targetWidth, estimatedTextWidth + horizontalPadding + 30)
    )
  );

  // Calculate optimal height based on number of lines
  // Account for word wrapping at the calculated width
  const charsPerLine = Math.floor(
    (optimalWidth - horizontalPadding - 20) / avgCharWidth
  );
  let totalLines = 0;
  for (const line of lines) {
    if (line.length <= charsPerLine) {
      totalLines += 1;
    } else {
      // Line wraps - calculate how many lines it needs
      totalLines += Math.ceil(line.length / charsPerLine);
    }
  }

  const estimatedTextHeight = totalLines * lineHeight;
  const optimalHeight = Math.min(
    maxHeight,
    Math.max(
      minHeight,
      headerHeight +
        estimatedTextHeight +
        contentVerticalPadding +
        actionsHeight
    )
  );

  return {
    width: Math.round(optimalWidth),
    height: Math.round(optimalHeight)
  };
}

export async function addCardToBoard(snippetPath, x, y) {
  try {
    if (!snippetPath) {
      console.error('No snippet path provided to addCardToBoard');
      return;
    }
    console.log('addCardToBoard called with path:', snippetPath);
    const board = getActiveBoard();
    if (!board) {
      console.error('No active board found');
      return;
    }
    const snippets = AppState.getSnippets();
    console.log('Available snippets in AppState:', Object.keys(snippets));
    const snippet = snippets[snippetPath];
    if (!snippet) {
      console.error('Snippet not found for path:', snippetPath);
      console.log('Available snippet paths:', Object.keys(snippets));
      showToast('Snippet not found', 'error');
      return;
    }
    // Validate coordinates
    const cardX = typeof x === 'number' && !isNaN(x) ? x : 50;
    const cardY = typeof y === 'number' && !isNaN(y) ? y : 50;
    // Find the next available color from the palette
    const usedColors = new Set();
    if (board.cards && Array.isArray(board.cards)) {
      board.cards.forEach(card => {
        if (card && card.color) {
          usedColors.add(card.color);
        }
      });
    }
    let nextColor = UI_CONSTANTS.CARD_COLOR_PALETTE[0];
    for (const color of UI_CONSTANTS.CARD_COLOR_PALETTE) {
      if (!usedColors.has(color)) {
        nextColor = color;
        break;
      }
    }
    // If all colors are used, cycle through them
    if (usedColors.size >= UI_CONSTANTS.CARD_COLOR_PALETTE.length) {
      nextColor =
        UI_CONSTANTS.CARD_COLOR_PALETTE[
          board.cards.length % UI_CONSTANTS.CARD_COLOR_PALETTE.length
        ];
    }

    // Calculate optimal size based on snippet content
    const optimalSize = calculateOptimalCardSize(snippet);

    const card = {
      id: `card-${Date.now()}`,
      snippetPath,
      x: cardX,
      y: cardY,
      width: optimalSize.width,
      height: optimalSize.height,
      locked: false,
      color: nextColor
    };
    if (!board.cards) {
      board.cards = [];
    }
    board.cards.push(card);
    await saveBoards();
    triggerAutosave(); // Add autosave trigger
    renderBoard();
    // Schedule partial sidebar update for better performance
    schedulePartialSidebarUpdate(board.id);
    showToast('Card added to board successfully', 'success');
  } catch (error) {
    console.error('Error adding card to board:', error);
    showToast('Error adding card to board', 'error');
  }
}
export async function removeCardFromBoard(cardId) {
  try {
    if (!cardId) {
      console.error('No card ID provided to removeCardFromBoard');
      return;
    }
    const board = getActiveBoard();
    if (!board) {
      console.error('No active board found');
      return;
    }
    // Check if card is locked
    const card = board.cards
      ? board.cards.find(c => c && c.id === cardId)
      : null;
    if (card && card.locked) {
      showToast('Cannot remove locked card. Unlock it first.', 'warning');
      return;
    }
    if (!board.cards) {
      console.error('Board has no cards array');
      return;
    }
    const originalLength = board.cards.length;
    board.cards = board.cards.filter(c => c && c.id !== cardId);
    if (board.cards.length === originalLength) {
      console.warn('Card not found for removal:', cardId);
      return;
    }
    await saveBoards();
    triggerAutosave(); // Add autosave trigger
    renderBoard();
    // Schedule partial sidebar update for better performance
    schedulePartialSidebarUpdate(board.id);
    showToast('Card removed from board', 'success');
  } catch (error) {
    console.error('Error removing card from board:', error);
    showToast('Error removing card from board', 'error');
  }
}
export async function clearBoard() {
  try {
    const board = getActiveBoard();
    if (!board) {
      console.error('No active board found');
      showToast('No active board found', 'error');
      return;
    }
    // Check if any cards are locked
    const lockedCards = board.cards
      ? board.cards.filter(card => card && card.locked)
      : [];
    if (lockedCards.length > 0) {
      showToast(
        `Cannot clear board: ${lockedCards.length} card(s) are locked. Unlock them first.`,
        'warning'
      );
      return;
    }
    const cardCount = board.cards ? board.cards.length : 0;
    // Show confirmation dialog
    const confirmed = await showConfirmationModal(
      'Clear Board',
      `Are you sure you want to clear "${board.name}"? This will remove all ${cardCount} card(s) from the board. This action cannot be undone.`,
      {
        confirmText: 'Clear Board',
        confirmClass: 'character-builder-btn-danger'
      }
    );
    if (!confirmed) {
      return;
    }
    // Clear all cards from the board
    board.cards = [];
    // Save the changes
    await saveBoards();
    triggerAutosave();
    // Re-render the board
    renderBoard();
    // Schedule partial sidebar update for better performance
    schedulePartialSidebarUpdate(board.id);
    showToast(`Cleared ${cardCount} card(s) from board`, 'success');
  } catch (error) {
    console.error('Error clearing board:', error);
    showToast('Error clearing board', 'error');
  }
}
export async function toggleCardLock(cardId) {
  try {
    if (!cardId) {
      console.error('No card ID provided to toggleCardLock');
      return;
    }
    const board = getActiveBoard();
    if (!board) {
      console.error('No active board found');
      return;
    }
    if (!board.cards) {
      console.error('Board has no cards array');
      return;
    }
    const card = board.cards.find(c => c && c.id === cardId);
    if (!card) {
      console.error('Card not found:', cardId);
      return;
    }
    card.locked = !card.locked;
    await saveBoards();
    triggerAutosave(); // Add autosave trigger
    renderBoard();
    showToast(`Card ${card.locked ? 'locked' : 'unlocked'}`, 'success');
  } catch (error) {
    console.error('Error toggling card lock:', error);
    showToast('Error toggling card lock', 'error');
  }
}

/**
 * Handle drag over events on the board
 * @param {DragEvent} e - The drag over event
 */
export function onBoardDragOver(e) {
  e.preventDefault();
  e.dataTransfer.dropEffect = 'copy';
  const board = e.currentTarget;
  if (board) {
    board.classList.add('drag-over-board');
  }
}
/**
 * Handle drag leave events on the board
 * @param {DragEvent} e - The drag leave event
 */
export function onBoardDragLeave(e) {
  const board = e.currentTarget;
  if (board && !board.contains(e.relatedTarget)) {
    board.classList.remove('drag-over-board');
  }
}
/**
 * Handle drop events on the board
 * @param {DragEvent} e - The drop event
 */
export async function onBoardDrop(e) {
  e.preventDefault();
  e.stopPropagation();
  const board = e.currentTarget;
  if (board) {
    board.classList.remove('drag-over-board');
  }
  try {
    const data = JSON.parse(e.dataTransfer.getData('application/json'));
    if (!data) {
      console.warn('No drag data received');
      return;
    }
    const boardRect = board.getBoundingClientRect();
    const x = e.clientX - boardRect.left;
    const y = e.clientY - boardRect.top;
    if (data.type === 'snippet-drag') {
      // Handle snippet drop from sidebar
      // Normalize the path to match the snippet cache format
      const normalizedPath = data.path.replace(/\\/g, '/');
      await addCardToBoard(normalizedPath, x, y);
    } else if (data.type === 'card-drag') {
      // Handle card drop from another board
      await handleCardDrop(data, x, y);
    } else if (data.type === 'board-drag') {
      // Save the current active board before switching
      window.lastActiveBoard = AppState.getCurrentBoard();
      // Find the dropped board by id or name
      const boards = AppState.getBoards();
      let droppedBoard = null;
      if (data.board && data.board.id) {
        droppedBoard = boards.find(b => b.id === data.board.id);
      } else if (data.path) {
        // Try to find by file path or name
        const fileName = data.path.split('/').pop();
        droppedBoard = boards.find(
          b => b.filePath && b.filePath.endsWith(fileName)
        );
        if (!droppedBoard) {
          droppedBoard = boards.find(
            b => b.name === fileName.replace(/\.json$/, '')
          );
        }
      }
      if (droppedBoard) {
        await setCurrentBoard(droppedBoard.id);
        // Update board header and tags
        renderBoardSelector();
        updateBoardTagsDisplay();
        // Optionally, show a toast
        showToast(`Switched to board: ${droppedBoard.name}`, 'success');
      } else {
        showToast('Dropped board not found', 'error');
      }
    }
  } catch (error) {
    console.error('Error handling board drop:', error);
    showToast('Error adding item to board', 'error');
  }
}
/**
 * Change card color
 * @param {string} cardId - The card ID
 * @param {string} newColor - The new color
 */
export async function changeCardColor(cardId, newColor) {
  try {
    const currentBoard = getActiveBoard();
    if (!currentBoard) {
      console.error('No active board found');
      return;
    }
    const card = currentBoard.cards.find(c => c.id === cardId);
    if (!card) {
      console.error('Card not found:', cardId);
      return;
    }
    card.color = newColor;
    await saveBoards();
    triggerAutosave();
    await renderBoard();
    showToast('Card color updated', 'success');
  } catch (error) {
    console.error('Error changing card color:', error);
    showToast('Error changing card color', 'error');
  }
}
/**
 * Handle dropping a card from another board (cross-board movement only)
 * @param {Object} data - The drag data
 * @param {number} x - The x position
 * @param {number} y - The y position
 */
async function handleCardDrop(data, x, y) {
  try {
    const activeBoard = getActiveBoard();
    if (!activeBoard) {
      console.error('No active board found');
      return;
    }
    // Only handle cross-board drags - same-board movement is handled by mouse dragging
    if (data.sourceBoard === activeBoard.id) {
      return;
    }
    // Cross-board drag - move card from source board to current board
    const sourceBoard = AppState.getBoards().find(
      b => b.id === data.sourceBoard
    );
    if (!sourceBoard) {
      console.error('Source board not found:', data.sourceBoard);
      return;
    }
    const card = sourceBoard.cards.find(c => c.id === data.cardId);
    if (!card) {
      console.error('Card not found in source board:', data.cardId);
      return;
    }
    // Remove card from source board
    sourceBoard.cards = sourceBoard.cards.filter(c => c.id !== data.cardId);
    // Add card to current board with new position
    const newCard = {
      ...card,
      x,
      y
    };
    activeBoard.cards.push(newCard);
    // Save changes
    await saveBoards();
    triggerAutosave();
    // Re-render both boards
    await renderBoard();
    showToast('Card moved to current board', 'success');
  } catch (error) {
    console.error('Error handling card drop:', error);
    showToast('Error moving card', 'error');
  }
}

/**
 * Toggle card colors on board
 */
export function toggleCardColors() {
  try {
    const currentShowColors = AppState.getShowCardColors();
    AppState.setShowCardColors(!currentShowColors);
    // Re-render the board to update card colors
    renderBoard();
    // Update button state
    const toggleSnippetColorsBtn = document.getElementById(
      'toggleSnippetColorsBtn'
    );
    if (toggleSnippetColorsBtn) {
      if (!currentShowColors) {
        toggleSnippetColorsBtn.classList.add('active');
        toggleSnippetColorsBtn.innerHTML =
          '<i data-feather="droplet"></i>Hide Colors';
      } else {
        toggleSnippetColorsBtn.classList.remove('active');
        toggleSnippetColorsBtn.innerHTML =
          '<i data-feather="droplet"></i>Colors';
      }
    }
    // Replace feather icons
    if (typeof feather !== 'undefined') {
      feather.replace();
    }
    showToast(
      `Card colors ${!currentShowColors ? 'enabled' : 'disabled'}`,
      'success'
    );
  } catch (error) {
    console.error('Error toggling card colors:', error);
    showToast('Error toggling card colors', 'error');
  }
}
