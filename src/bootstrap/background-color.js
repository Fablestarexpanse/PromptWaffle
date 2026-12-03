import { AppState } from '../state/appState.js';
import { showToast } from '../utils/index.js';
import { triggerAutosave } from './index.js';

// Background Color Picker functionality - now uses unified color picker
export function openBackgroundColorPicker() {
  try {
    // Get current background color from the board
    const promptBoard = document.getElementById('promptBoard');
    let currentColor = '#2F3136'; // Default color
    if (promptBoard) {
      const computedStyle = window.getComputedStyle(promptBoard);
      const backgroundColor = computedStyle.backgroundColor;
      // Convert RGB to hex if needed
      if (backgroundColor && backgroundColor !== 'rgba(0, 0, 0, 0)') {
        currentColor = rgbToHex(backgroundColor);
      }
    }
    // Import and use the unified color picker
    import('../ui/menus/color.js')
      .then(colorModule => {
        colorModule.showBoardBackgroundColorPicker(
          currentColor,
          applyBackgroundColor
        );
      })
      .catch(error => {
        console.error('Error importing color picker:', error);
        showToast('Error opening color picker', 'error');
      });
  } catch (error) {
    console.error('Error opening background color picker:', error);
    showToast('Error opening color picker', 'error');
  }
}
function rgbToHex(rgb) {
  // Convert rgb(r, g, b) to hex
  const match = rgb.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*[\d.]+)?\)/);
  if (match) {
    const r = parseInt(match[1], 10).toString(16).padStart(2, '0');
    const g = parseInt(match[2], 10).toString(16).padStart(2, '0');
    const b = parseInt(match[3], 10).toString(16).padStart(2, '0');
    return `#${r}${g}${b}`;
  }
  return '#2F3136';
}
function isValidHexColor(color) {
  return /^#[0-9A-F]{6}$/i.test(color);
}
async function applyBackgroundColor(color) {
  try {
    if (!color || typeof color !== 'string') {
      console.error('Invalid color provided to applyBackgroundColor:', color);
      return;
    }
    if (!isValidHexColor(color)) {
      showToast('Invalid color format', 'error');
      return;
    }
    // Apply the background color to the board
    const promptBoard = document.getElementById('promptBoard');
    if (promptBoard) {
      promptBoard.style.backgroundColor = color;
      // Save the background color to app state
      AppState.setBoardBackgroundColor(color);
      // Trigger autosave
      try {
        const { triggerAutosave } = await import('./state.js');
        triggerAutosave();
      } catch (error) {
        console.error('Failed to trigger autosave:', error);
      }
      showToast(`Background color applied: ${color}`, 'success');
    }
  } catch (error) {
    console.error('Error applying background color:', error);
    showToast('Error applying background color', 'error');
  }
}
