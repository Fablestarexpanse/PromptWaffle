import { AppState } from '../../state/appState.js';
import { escapeHtml } from '../../utils/index.js';
import { showToast } from '../../utils/index.js';
import { getActiveBoard } from '../board/board-manager.js';

const compiledCache = new Map();

/**
 * Clear the compiled prompt cache
 */
export function clearCompiledPromptCache() {
  compiledCache.clear();
  console.log('Compiled prompt cache cleared');
}

function generateCacheKey(board, showColors) {
  const cardData = board.cards.map(c => ({
    id: c.id,
    x: c.x,
    y: c.y,
    color: c.color,
    snippetPath: c.snippetPath,
    customText: c.customText
  }));
  return `${board.id}-${showColors}-${JSON.stringify(cardData)}`;
}
function generateCompiledPrompt(activeBoard) {
  // Sort cards by position: top-to-bottom, then left-to-right
  // Use a tolerance of 30px for "same row" detection
  const sortedCards = activeBoard.cards.slice().sort((a, b) => {
    // Ensure we have valid positions
    const aY = a.y !== undefined && a.y !== null ? a.y : 0;
    const bY = b.y !== undefined && b.y !== null ? b.y : 0;
    const aX = a.x !== undefined && a.x !== null ? a.x : 0;
    const bX = b.x !== undefined && b.x !== null ? b.x : 0;

    const yDifference = aY - bY;
    // If cards are within 30px vertically, sort by x position (left to right)
    if (Math.abs(yDifference) < 30) {
      return aX - bX;
    }
    // Otherwise sort by y position (top to bottom)
    return yDifference;
  });
  const snippets = AppState.getSnippets();
  const showCompiledColors = AppState.getShowCompiledColors();
  const compiledHtml = sortedCards
    .map(card => {
      const snippet = snippets[card.snippetPath];
      if (!snippet) return '';
      const text = card.customText || snippet.text || '';
      if (!text) return '';
      const escapedText = escapeHtml(text);
      const style = showCompiledColors
        ? `style="background-color: ${card.color || '#40444b'}; color: white; text-shadow: 0 0 5px rgba(0,0,0,0.4);"`
        : '';
      return `<span ${style}>${escapedText}</span>`;
    })
    .filter(Boolean)
    .join(',');
  return compiledHtml;
}
export function updateCompiledPrompt(forceUpdate = false) {
  const container = document.getElementById('compiledPrompt');
  if (!container) return;
  const activeBoard = getActiveBoard();
  if (!activeBoard || !activeBoard.cards) {
    container.innerHTML = '';
    return;
  }
  const showCompiledColors = AppState.getShowCompiledColors();
  const cacheKey = generateCacheKey(activeBoard, showCompiledColors);

  // If forceUpdate is true, skip cache and regenerate
  if (!forceUpdate && compiledCache.has(cacheKey)) {
    container.innerHTML = compiledCache.get(cacheKey);
    return;
  }

  const compiledHtml = generateCompiledPrompt(activeBoard);
  if (compiledCache.size > 50) {
    const oldestKey = compiledCache.keys().next().value;
    compiledCache.delete(oldestKey);
  }
  compiledCache.set(cacheKey, compiledHtml);
  container.innerHTML = compiledHtml;
}

/**
 * Copy compiled prompt to clipboard
 */
export async function copyCompiledPrompt() {
  try {
    const container = document.getElementById('compiledPrompt');
    if (!container) {
      showToast('Compiled prompt not found', 'error');
      return;
    }
    // Get the text content without HTML tags
    const textContent = container.textContent || container.innerText;
    if (!textContent.trim()) {
      showToast('No compiled prompt to copy', 'error');
      return;
    }
    // Try browser clipboard API first (more reliable)
    try {
      await navigator.clipboard.writeText(textContent);
      showToast('Compiled prompt copied to clipboard', 'success');
    } catch (clipboardError) {
      // Fallback to Electron API
      if (
        window.electronAPI &&
        typeof window.electronAPI.writeText === 'function'
      ) {
        try {
          await window.electronAPI.writeText(textContent);
          showToast('Compiled prompt copied to clipboard', 'success');
        } catch (electronError) {
          console.error('Electron clipboard error:', electronError);
          showToast('Clipboard not available', 'error');
        }
      } else {
        console.error('No clipboard API available, trying fallback method');
        // Fallback: create temporary textarea and copy
        try {
          const textarea = document.createElement('textarea');
          textarea.value = textContent;
          textarea.style.position = 'fixed';
          textarea.style.left = '-9999px';
          document.body.appendChild(textarea);
          textarea.select();
          document.execCommand('copy');
          document.body.removeChild(textarea);
          showToast('Compiled prompt copied to clipboard', 'success');
        } catch (fallbackError) {
          console.error('Fallback copy failed:', fallbackError);
          showToast('Clipboard not available', 'error');
        }
      }
    }
  } catch (error) {
    console.error('Error copying compiled prompt:', error);
    showToast('Error copying to clipboard', 'error');
  }
}
/**
 * Save compiled prompt as a new snippet
 */
export async function saveCompiledSnippet() {
  try {
    const container = document.getElementById('compiledPrompt');
    if (!container) {
      showToast('Compiled prompt not found', 'error');
      return;
    }
    // Get the text content without HTML tags
    const textContent = container.textContent || container.innerText;
    if (!textContent.trim()) {
      showToast('No compiled prompt to save', 'error');
      return;
    }
    // Collect all tags from snippets on the board
    const activeBoard = getActiveBoard();
    const allTags = new Set();
    if (activeBoard && activeBoard.cards && activeBoard.cards.length > 0) {
      const snippets = AppState.getSnippets();
      activeBoard.cards.forEach(card => {
        const snippet = snippets[card.snippetPath];
        if (snippet && snippet.tags && Array.isArray(snippet.tags)) {
          snippet.tags.forEach(tag => {
            if (tag && tag.trim()) {
              allTags.add(tag.trim());
            }
          });
        }
      });
    }
    const combinedTags = Array.from(allTags).join(', ');
    // Open snippet modal with pre-filled text
    const modal = document.getElementById('snippetModal');
    if (!modal) {
      showToast('Snippet modal not found', 'error');
      return;
    }
    const textInput = document.getElementById('snippetTextInput');
    if (textInput) {
      textInput.value = textContent;
    }
    // Pre-fill tags input with collected tags
    const tagsInput = document.getElementById('snippetTagsInput');
    if (tagsInput) {
      tagsInput.value = combinedTags;
    }
    // Set modal title to indicate it's saving compiled prompt
    const title = document.getElementById('snippetModalTitle');
    if (title) {
      title.textContent = 'Save Compiled Prompt as Snippet';
    }
    // Change button text
    const confirmBtn = document.getElementById('createSnippetConfirmBtn');
    if (confirmBtn) {
      confirmBtn.textContent = 'Save Snippet';
    }
    // Populate folder dropdown
    const folderSelect = document.getElementById('snippetFolderSelect');
    if (folderSelect && window.sidebarTree) {
      try {
        // Import the functions we need
        const { getAllFolders, populateFolderDropdown } = await import(
          '../sidebar.js'
        );
        const folders = getAllFolders(window.sidebarTree);
        populateFolderDropdown(folderSelect, folders, '');
      } catch (importError) {
        console.error('Error importing folder functions:', importError);
      }
    }
    // Show the modal
    modal.style.display = 'flex';
    // Focus the text input
    if (textInput) {
      textInput.focus();
      textInput.select();
    }
    // Ensure feather icons are rendered
    try {
      if (typeof feather !== 'undefined') {
        feather.replace();
      }
    } catch (iconError) {
      console.warn('Error replacing feather icons:', iconError);
    }
    // Re-setup event handlers for the modal buttons
    try {
      const newFolderBtn = document.getElementById('newFolderFromSnippetBtn');
      const createInlineBtn = document.getElementById('createInlineFolderBtn');
      const cancelInlineBtn = document.getElementById('cancelInlineFolderBtn');
      if (newFolderBtn) {
        newFolderBtn.onclick = () => {
          const inlineCreation = modal.querySelector('#inlineFolderCreation');
          if (inlineCreation) {
            inlineCreation.style.display = 'block';
            const input = inlineCreation.querySelector('#newFolderNameInput');
            if (input) {
              input.value = '';
              input.focus();
            }
          }
        };
      }
      if (createInlineBtn) {
        createInlineBtn.onclick = async () => {
          const inlineCreation = modal.querySelector('#inlineFolderCreation');
          if (!inlineCreation) return;
          const input = inlineCreation.querySelector('#newFolderNameInput');
          if (!input) return;
          const folderName = input.value.trim();
          if (!folderName) {
            showToast('Please enter a folder name', 'error');
            return;
          }
          // Get the current folder selection
          const folderSelect = document.getElementById('snippetFolderSelect');
          const parentPath = folderSelect ? folderSelect.value : '';
          // Create the folder
          try {
            const { createInlineFolder } = await import('../sidebar.js');
            await createInlineFolder();
            // Refresh the folder dropdown
            if (folderSelect && window.sidebarTree) {
              const { getAllFolders, populateFolderDropdown } = await import(
                '../sidebar.js'
              );
              const folders = getAllFolders(window.sidebarTree);
              populateFolderDropdown(folderSelect, folders, parentPath);
            }
            // Hide the inline creation form
            inlineCreation.style.display = 'none';
            showToast(`Created folder: ${folderName}`, 'success');
          } catch (error) {
            console.error('Error creating inline folder:', error);
            showToast('Error creating folder', 'error');
          }
        };
      }
      if (cancelInlineBtn) {
        cancelInlineBtn.onclick = () => {
          const inlineCreation = modal.querySelector('#inlineFolderCreation');
          if (inlineCreation) {
            inlineCreation.style.display = 'none';
          }
        };
      }
    } catch (error) {
      console.error('Error setting up modal event handlers:', error);
    }
    showToast('Ready to save compiled prompt as snippet', 'info');
  } catch (error) {
    console.error('Error saving compiled prompt as snippet:', error);
    showToast('Error opening snippet modal', 'error');
  }
}

/**
 * Toggle compiled prompt colors
 */
export function toggleCompiledColors() {
  try {
    const currentShowColors = AppState.getShowCompiledColors();
    AppState.setShowCompiledColors(!currentShowColors);
    // Update the compiled prompt display
    updateCompiledPrompt();
    // Update button state
    const toggleColorBtn = document.getElementById('toggleColorBtn');
    if (toggleColorBtn) {
      if (!currentShowColors) {
        toggleColorBtn.classList.add('active');
        toggleColorBtn.textContent = 'Hide Colors';
      } else {
        toggleColorBtn.classList.remove('active');
        toggleColorBtn.textContent = 'Toggle Colors';
      }
    }
    showToast(
      `Colors ${!currentShowColors ? 'enabled' : 'disabled'}`,
      'success'
    );
  } catch (error) {
    console.error('Error toggling compiled colors:', error);
    showToast('Error toggling colors', 'error');
  }
}
/**
 * Toggle compiled prompt expansion
 */
export function toggleCompiledPromptExpansion() {
  try {
    const compiledPrompt = document.querySelector('.compiled-prompt');
    const expandBtn = document.getElementById('expandCompiledBtn');
    if (!compiledPrompt || !expandBtn) {
      console.error('Compiled prompt elements not found');
      return;
    }
    const isExpanded = compiledPrompt.classList.contains('expanded');
    if (isExpanded) {
      compiledPrompt.classList.remove('expanded');
      expandBtn.innerHTML = '<i data-feather="chevron-up"></i>';
    } else {
      compiledPrompt.classList.add('expanded');
      expandBtn.innerHTML = '<i data-feather="chevron-down"></i>';
    }
    // Replace feather icons
    if (typeof feather !== 'undefined') {
      feather.replace();
    }
  } catch (error) {
    console.error('Error toggling compiled prompt expansion:', error);
  }
}
