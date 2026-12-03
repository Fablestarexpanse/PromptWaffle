import { AppState } from '../../state/appState.js';
import { showToast } from '../../utils/index.js';
import { triggerAutosave } from '../index.js';
import { renderBoardImages } from '../images/reference-images.js';

export async function renderLivePreviewThumbnail(container) {
  try {
    // Get the latest image from the monitored folder
    const files = await window.electronAPI.readdir(currentMonitoredFolder);
    // Filter for image files and get their stats
    const imageFiles = [];
    for (const file of files) {
      if (file.isFile) {
        const fileName = file.name.toLowerCase();
        if (
          fileName.endsWith('.png') ||
          fileName.endsWith('.jpg') ||
          fileName.endsWith('.jpeg') ||
          fileName.endsWith('.webp') ||
          fileName.endsWith('.gif') ||
          fileName.endsWith('.bmp')
        ) {
          const filePath = `${currentMonitoredFolder}/${file.name}`;
          const stats = await window.electronAPI.stat(filePath);
          if (stats) {
            imageFiles.push({
              name: file.name,
              path: filePath,
              mtime: new Date(stats.mtime),
              size: stats.size
            });
          }
        }
      }
    }
    // Sort by modification time (newest first)
    imageFiles.sort((a, b) => b.mtime - a.mtime);
    if (imageFiles.length > 0) {
      const latestImage = imageFiles[0];
      const imagePath = latestImage.path.replace(/\\/g, '/'); // Normalize path separators
      // Create live preview thumbnail
      const liveThumbDiv = document.createElement('div');
      liveThumbDiv.className = 'live-preview-thumb';
      liveThumbDiv.title = `Live: ${latestImage.name}`;
      liveThumbDiv.style.display = 'inline-block';
      liveThumbDiv.style.margin = '0'; // No extra margin needed in dedicated container
      liveThumbDiv.style.verticalAlign = 'top';
      liveThumbDiv.style.width = '96px';
      liveThumbDiv.style.height = '96px';
      liveThumbDiv.style.background = '#23272e';
      liveThumbDiv.style.borderRadius = '8px';
      liveThumbDiv.style.overflow = 'hidden';
      liveThumbDiv.style.position = 'relative';
      liveThumbDiv.style.boxShadow = '0 2px 8px rgba(0,0,0,0.12)';
      liveThumbDiv.style.border = '2px solid #7289da'; // Blue border to indicate live preview
      liveThumbDiv.style.borderLeft = '4px solid #7289da'; // Extra left border for separation
      const img = document.createElement('img');
      img.src = `file://${imagePath}`;
      img.alt = `Live: ${latestImage.name}`;
      img.style.width = '100%';
      img.style.height = '100%';
      img.style.objectFit = 'cover';
      img.onload = () => {
        // Image loaded successfully
      };
      img.onerror = () => {
        console.error('[Live Preview] Failed to load image:', imagePath);
        img.src = '';
        img.style.background = '#eee';
        img.style.color = '#888';
        img.style.display = 'flex';
        img.style.alignItems = 'center';
        img.style.justifyContent = 'center';
        img.style.fontSize = '12px';
        img.style.fontWeight = 'bold';
        img.alt = 'Live Preview Error';
        liveThumbDiv.innerHTML =
          '<div style="width:100%;height:100%;display:flex;align-items:center;justify-content:center;color:#888;font-size:12px;">Live Preview Error</div>';
      };
      liveThumbDiv.appendChild(img);
      // Add live indicator
      const liveIndicator = document.createElement('div');
      liveIndicator.style.position = 'absolute';
      liveIndicator.style.top = '4px';
      liveIndicator.style.left = '4px';
      liveIndicator.style.background = '#7289da';
      liveIndicator.style.color = 'white';
      liveIndicator.style.padding = '2px 6px';
      liveIndicator.style.borderRadius = '4px';
      liveIndicator.style.fontSize = '10px';
      liveIndicator.style.fontWeight = 'bold';
      liveIndicator.textContent = 'LIVE';
      liveThumbDiv.appendChild(liveIndicator);
      // Add "Newest Generation" label at the bottom
      const newestLabel = document.createElement('div');
      newestLabel.style.position = 'absolute';
      newestLabel.style.bottom = '0';
      newestLabel.style.left = '0';
      newestLabel.style.right = '0';
      newestLabel.style.background = 'rgba(0, 0, 0, 0.8)';
      newestLabel.style.color = 'white';
      newestLabel.style.padding = '4px 6px';
      newestLabel.style.fontSize = '10px';
      newestLabel.style.fontWeight = 'bold';
      newestLabel.style.textAlign = 'center';
      newestLabel.style.borderBottomLeftRadius = '6px';
      newestLabel.style.borderBottomRightRadius = '6px';
      newestLabel.textContent = 'NEWEST GENERATION';
      liveThumbDiv.appendChild(newestLabel);
      // Add click handler to the entire thumbnail as a fallback
      liveThumbDiv.onclick = e => {
        if (!e.target.closest('.controls-overlay')) {
          // Only trigger if not clicking on controls
          const imageData = {
            filename: latestImage.name,
            path: imagePath,
            mtime: latestImage.mtime,
            size: latestImage.size
          };

          window.electronAPI.openImageViewer(imageData);
        }
      };
      // Add controls overlay
      const controlsOverlay = document.createElement('div');
      controlsOverlay.className = 'controls-overlay';
      controlsOverlay.style.position = 'absolute';
      controlsOverlay.style.top = '4px';
      controlsOverlay.style.right = '4px';
      controlsOverlay.style.display = 'flex';
      controlsOverlay.style.flexDirection = 'column';
      controlsOverlay.style.gap = '4px';
      controlsOverlay.style.zIndex = '10';
      controlsOverlay.style.opacity = '0';
      controlsOverlay.style.transition = 'opacity 0.2s ease';

      // Expand button - opens in modal like other thumbnails
      const expandBtn = document.createElement('button');
      expandBtn.innerHTML = '<i data-feather="maximize-2"></i>';
      expandBtn.title = 'View full size';
      expandBtn.style.cursor = 'pointer';
      expandBtn.style.background = '#40444b';
      expandBtn.style.border = 'none';
      expandBtn.style.borderRadius = '4px';
      expandBtn.style.color = '#dcddde';
      expandBtn.style.padding = '4px';
      expandBtn.style.width = '24px';
      expandBtn.style.height = '24px';
      expandBtn.style.display = 'flex';
      expandBtn.style.alignItems = 'center';
      expandBtn.style.justifyContent = 'center';
      expandBtn.style.transition = 'all 0.2s ease';
      expandBtn.style.opacity = '0.8';
      expandBtn.onclick = e => {
        e.stopPropagation();
        e.preventDefault();
        // Open the live preview image in a modal
        viewLivePreviewImage(latestImage.name, imagePath);
      };
      expandBtn.onmouseenter = () => {
        expandBtn.style.background = '#5865f2';
        expandBtn.style.opacity = '1';
        expandBtn.style.transform = 'scale(1.1)';
      };
      expandBtn.onmouseleave = () => {
        expandBtn.style.background = '#40444b';
        expandBtn.style.opacity = '0.8';
        expandBtn.style.transform = 'scale(1)';
      };
      controlsOverlay.appendChild(expandBtn);

      // Show controls on hover
      liveThumbDiv.onmouseenter = () => {
        controlsOverlay.style.opacity = '1';
      };
      liveThumbDiv.onmouseleave = () => {
        controlsOverlay.style.opacity = '0';
      };

      liveThumbDiv.appendChild(controlsOverlay);
      container.appendChild(liveThumbDiv);
      // Initialize Feather icons for the new buttons
      if (typeof feather !== 'undefined') {
        feather.replace();
      }
    } else {
      // Create placeholder thumbnail when no images found
      const placeholderDiv = document.createElement('div');
      placeholderDiv.className = 'live-preview-thumb-placeholder';
      placeholderDiv.title = 'No images found in monitored folder';
      placeholderDiv.style.display = 'inline-block';
      placeholderDiv.style.margin = '0 8px 8px 128px'; // Extra right margin to separate from regular thumbnails
      placeholderDiv.style.verticalAlign = 'top';
      placeholderDiv.style.width = '96px';
      placeholderDiv.style.height = '96px';
      placeholderDiv.style.background = '#ff4444'; // Red background
      placeholderDiv.style.borderRadius = '8px';
      placeholderDiv.style.overflow = 'hidden';
      placeholderDiv.style.position = 'relative';
      placeholderDiv.style.boxShadow = '0 2px 8px rgba(0,0,0,0.12)';
      placeholderDiv.style.border = '2px solid #ff6666';
      placeholderDiv.style.borderLeft = '4px solid #ff6666'; // Extra left border for separation
      placeholderDiv.style.display = 'flex';
      placeholderDiv.style.alignItems = 'center';
      placeholderDiv.style.justifyContent = 'center';
      placeholderDiv.style.color = 'white';
      placeholderDiv.style.fontSize = '12px';
      placeholderDiv.style.fontWeight = 'bold';
      placeholderDiv.style.textAlign = 'center';
      placeholderDiv.innerHTML = 'LIVE<br>NO IMAGES';
      // Add live indicator
      const liveIndicator = document.createElement('div');
      liveIndicator.style.position = 'absolute';
      liveIndicator.style.top = '4px';
      liveIndicator.style.left = '4px';
      liveIndicator.style.background = '#7289da';
      liveIndicator.style.color = 'white';
      liveIndicator.style.padding = '2px 6px';
      liveIndicator.style.borderRadius = '4px';
      liveIndicator.style.fontSize = '10px';
      liveIndicator.style.fontWeight = 'bold';
      liveIndicator.textContent = 'LIVE';
      placeholderDiv.appendChild(liveIndicator);
      // Add "Newest Generation" label at the bottom
      const newestLabel = document.createElement('div');
      newestLabel.style.position = 'absolute';
      newestLabel.style.bottom = '0';
      newestLabel.style.left = '0';
      newestLabel.style.right = '0';
      newestLabel.style.background = 'rgba(0, 0, 0, 0.8)';
      newestLabel.style.color = 'white';
      newestLabel.style.padding = '4px 6px';
      newestLabel.style.fontSize = '10px';
      newestLabel.style.fontWeight = 'bold';
      newestLabel.style.textAlign = 'center';
      newestLabel.style.borderBottomLeftRadius = '6px';
      newestLabel.style.borderBottomRightRadius = '6px';
      newestLabel.textContent = 'NEWEST GENERATION';
      placeholderDiv.appendChild(newestLabel);
      // No controls overlay for placeholder - just the live indicator
      placeholderDiv.appendChild(liveIndicator);
      container.appendChild(placeholderDiv);
      // Initialize Feather icons for the new buttons
      if (typeof feather !== 'undefined') {
        feather.replace();
      }
    }
  } catch (error) {
    console.error('Error rendering live preview thumbnail:', error);
    // Create error placeholder thumbnail
    const errorDiv = document.createElement('div');
    errorDiv.className = 'live-preview-thumb-error';
    errorDiv.title = 'Error monitoring folder';
    errorDiv.style.display = 'inline-block';
    errorDiv.style.margin = '0 8px 8px 128px'; // Extra right margin to separate from regular thumbnails
    errorDiv.style.verticalAlign = 'top';
    errorDiv.style.width = '96px';
    errorDiv.style.height = '96px';
    errorDiv.style.background = '#ff4444'; // Red background
    errorDiv.style.borderRadius = '8px';
    errorDiv.style.overflow = 'hidden';
    errorDiv.style.position = 'relative';
    errorDiv.style.boxShadow = '0 2px 8px rgba(0,0,0,0.12)';
    errorDiv.style.border = '2px solid #ff6666';
    errorDiv.style.borderLeft = '4px solid #ff6666'; // Extra left border for separation
    errorDiv.style.display = 'flex';
    errorDiv.style.alignItems = 'center';
    errorDiv.style.justifyContent = 'center';
    errorDiv.style.color = 'white';
    errorDiv.style.fontSize = '12px';
    errorDiv.style.fontWeight = 'bold';
    errorDiv.style.textAlign = 'center';
    errorDiv.innerHTML = 'LIVE<br>ERROR';
    // Add live indicator
    const liveIndicator = document.createElement('div');
    liveIndicator.style.position = 'absolute';
    liveIndicator.style.top = '4px';
    liveIndicator.style.left = '4px';
    liveIndicator.style.background = '#7289da';
    liveIndicator.style.color = 'white';
    liveIndicator.style.padding = '2px 6px';
    liveIndicator.style.borderRadius = '4px';
    liveIndicator.style.fontSize = '10px';
    liveIndicator.style.fontWeight = 'bold';
    liveIndicator.textContent = 'LIVE';
    errorDiv.appendChild(liveIndicator);
    // Add "Newest Generation" label at the bottom
    const newestLabel = document.createElement('div');
    newestLabel.style.position = 'absolute';
    newestLabel.style.bottom = '0';
    newestLabel.style.left = '0';
    newestLabel.style.right = '0';
    newestLabel.style.background = 'rgba(0, 0, 0, 0.8)';
    newestLabel.style.color = 'white';
    newestLabel.style.padding = '4px 6px';
    newestLabel.style.fontSize = '10px';
    newestLabel.style.fontWeight = 'bold';
    newestLabel.style.textAlign = 'center';
    newestLabel.style.borderBottomLeftRadius = '6px';
    newestLabel.style.borderBottomRightRadius = '6px';
    newestLabel.textContent = 'NEWEST GENERATION';
    errorDiv.appendChild(newestLabel);
    // No controls overlay for error - just the live indicator
    errorDiv.appendChild(liveIndicator);
    container.appendChild(errorDiv);
    // Initialize Feather icons for the new buttons
    if (typeof feather !== 'undefined') {
      feather.replace();
    }
  }
}
// Ensure thumbnails are rendered when switching boards
export async function onBoardSwitch() {
  // renderBoardImages() is already called by renderBoard() in setCurrentBoard()
  // No need to call it again here to prevent duplication
}
export function viewLivePreviewImage(filename, imagePath) {
  // Create modal overlay for live preview image
  const overlay = document.createElement('div');
  overlay.className = 'image-viewer-overlay';
  overlay.innerHTML = `
      <div class="image-viewer-content">
        <div class="image-viewer-header">
          <h3>${filename} (Live Preview)</h3>
          <button data-action="close" title="Close">
            <i data-feather="x"></i>
            </button>
          </div>
        <div class="image-viewer-loading">Loading...</div>
        <div class="image-viewer-info">
          Path: ${imagePath}
        </div>
      </div>
    `;
  document.body.appendChild(overlay);
  // Load image using the path property
  let imageSrc = '';
  try {
    // Normalize the path for file:// protocol
    let normalizedPath = imagePath;
    normalizedPath = normalizedPath.replace(/\\/g, '/');
    // For Windows paths, we need to handle the drive letter properly
    if (normalizedPath.match(/^[a-zA-Z]:/)) {
      imageSrc = `file:///${normalizedPath}`;
    } else {
      imageSrc = `file://${normalizedPath}`;
    }
    // Test if the image loads successfully
    const testImg = new Image();
    testImg.onload = () => {
      // Image loaded successfully, replace loading text
      const loadingDiv = overlay.querySelector('.image-viewer-loading');
      loadingDiv.innerHTML = `<img src="${imageSrc}" alt="${filename}" style="max-width: 100%; max-height: 70vh; object-fit: contain;">`;
    };
    testImg.onerror = () => {
      // Image failed to load, show error
      console.warn('Failed to load live preview image:', imagePath);
      const loadingDiv = overlay.querySelector('.image-viewer-loading');
      loadingDiv.innerHTML = `
          <div style="display: flex; align-items: center; justify-content: center; height: 200px; color: #888; font-size: 16px;">
            <div style="text-align: center;">
              <div style="margin-bottom: 10px;">⚠️</div>
              <div>Image not found</div>
              <div style="font-size: 12px; margin-top: 5px;">${filename}</div>
            </div>
          </div>
        `;
    };
    testImg.src = imageSrc;
  } catch (error) {
    console.warn(
      'Error loading live preview image for',
      filename,
      ':',
      error.message
    );
    const loadingDiv = overlay.querySelector('.image-viewer-loading');
    loadingDiv.innerHTML = `
        <div style="display: flex; align-items: center; justify-content: center; height: 200px; color: #888; font-size: 16px;">
          <div style="text-align: center;">
            <div style="margin-bottom: 10px;">❌</div>
            <div>Error loading image</div>
            <div style="font-size: 12px; margin-top: 5px;">${filename}</div>
          </div>
        </div>
      `;
  }
  // Add close button event listener
  const closeBtn = overlay.querySelector('[data-action="close"]');
  closeBtn.onclick = () => {
    overlay.remove();
  };
  // Close on background click
  overlay.onclick = e => {
    if (e.target === overlay) {
      overlay.remove();
    }
  };
  feather.replace();
}
async function updateLivePreviewThumbnail(latestImage) {
  try {
    // Find the existing live preview thumbnail
    const existingThumb = document.querySelector('.live-preview-thumb');
    if (!existingThumb) {
      await renderBoardImages();
      return;
    }
    if (latestImage) {
      // Update the existing thumbnail with new image
      const imagePath = latestImage.path.replace(/\\/g, '/');
      // Update the image source
      const img = existingThumb.querySelector('img');
      if (img) {
        img.src = `file://${imagePath}`;
        img.alt = `Live: ${latestImage.name}`;
        img.title = `Live: ${latestImage.name}`;
      }
      // Update the title
      existingThumb.title = `Live: ${latestImage.name}`;
      // Update the newest generation label
      const newestLabel = existingThumb.querySelector(
        'div[style*="NEWEST GENERATION"]'
      );
      if (newestLabel) {
        newestLabel.textContent = 'NEWEST GENERATION';
      }
      // Update the expand button click handler with new image data
      const expandBtn = existingThumb.querySelector('.controls-overlay button');
      if (expandBtn) {
        expandBtn.onclick = e => {
          e.stopPropagation();
          // Open the live preview image in a modal with updated data
          viewLivePreviewImage(latestImage.name, imagePath);
        };
      }
    } else {
      // No image found, show placeholder
      const img = existingThumb.querySelector('img');
      if (img) {
        img.src = '';
        img.style.background = '#ff4444';
        img.style.display = 'flex';
        img.style.alignItems = 'center';
        img.style.justifyContent = 'center';
        img.style.color = 'white';
        img.style.fontSize = '12px';
        img.style.fontWeight = 'bold';
        img.alt = 'Live Preview Error';
        existingThumb.innerHTML =
          '<div style="width:100%;height:100%;display:flex;align-items:center;justify-content:center;color:white;font-size:12px;font-weight:bold;">LIVE<br>NO IMAGES</div>';
      }
      // Add back the live indicator and controls
      const liveIndicator = document.createElement('div');
      liveIndicator.style.position = 'absolute';
      liveIndicator.style.top = '4px';
      liveIndicator.style.left = '4px';
      liveIndicator.style.background = '#7289da';
      liveIndicator.style.color = 'white';
      liveIndicator.style.padding = '2px 6px';
      liveIndicator.style.borderRadius = '4px';
      liveIndicator.style.fontSize = '10px';
      liveIndicator.style.fontWeight = 'bold';
      liveIndicator.textContent = 'LIVE';
      existingThumb.appendChild(liveIndicator);
    }
  } catch (error) {
    console.error('[Live Preview] Error updating thumbnail:', error);
    // Fallback to full re-render if there's an error
    await renderBoardImages();
  }
}

// Live Image Preview functionality
let livePreviewInterval = null;
export let currentMonitoredFolder = null;
let lastLivePreviewImage = null; // Track the last image to detect changes
export async function handleFolderSelection() {
  // If already monitoring a folder, stop monitoring
  if (currentMonitoredFolder) {
    await stopLivePreview();
    showToast('Stopped monitoring folder', 'success');
    return;
  }
  // Otherwise, start monitoring a new folder
  if (!window.electronAPI || !window.electronAPI.openFolderDialog) {
    showToast('Folder picker API not available', 'error');
    return;
  }
  const result = await window.electronAPI.openFolderDialog();
  if (result.canceled || !result.filePaths || !result.filePaths.length) {
    return;
  }
  const folderPath = result.filePaths[0];
  await startLivePreview(folderPath);
}
export async function startLivePreview(folderPath) {
  try {
    // Stop any existing monitoring
    if (livePreviewInterval) {
      clearInterval(livePreviewInterval);
    }
    currentMonitoredFolder = folderPath;
    lastLivePreviewImage = null; // Reset the last image tracking
    // Save the monitored folder to app state
    AppState.setMonitoredFolder(folderPath);
    // Trigger autosave to persist the monitored folder
    try {
      const { triggerAutosave } = await import('../state.js');
      triggerAutosave();
    } catch (error) {
      console.error('Failed to trigger autosave:', error);
    }
    // Update the folder button to show current folder
    const setFolderBtn = document.getElementById('setFolderBtn');
    if (setFolderBtn) {
      const folderName = folderPath.split(/[/\\]/).pop();
      setFolderBtn.innerHTML = `<i data-feather="folder"></i>${folderName}`;
      setFolderBtn.title = `Monitoring: ${folderPath}`;
      setFolderBtn.classList.add('monitoring');
      // Update the description to show monitoring status
      const description = setFolderBtn.parentElement.querySelector(
        '.folder-monitor-description'
      );
      if (description) {
        description.textContent = `Monitoring: ${folderName}`;
        description.style.color = '#57f287';
      }
    }
    // Start monitoring and render the live preview thumbnail
    await updateLivePreview();
    livePreviewInterval = setInterval(updateLivePreview, 3000); // Check every 3 seconds
    showToast(
      `Started monitoring folder: ${folderPath.split(/[/\\]/).pop()}`,
      'success'
    );
    // Replace Feather icons
    if (typeof feather !== 'undefined') {
      feather.replace();
    }
  } catch (error) {
    console.error('Error starting live preview:', error);
    showToast('Error starting live preview', 'error');
  }
}
async function updateLivePreview() {
  if (!currentMonitoredFolder) return;
  try {
    // Get all files in the folder
    const files = await window.electronAPI.readdir(currentMonitoredFolder);
    // Filter for image files and get their stats
    const imageFiles = [];
    for (const file of files) {
      if (file.isFile) {
        const fileName = file.name.toLowerCase();
        if (
          fileName.endsWith('.png') ||
          fileName.endsWith('.jpg') ||
          fileName.endsWith('.jpeg') ||
          fileName.endsWith('.webp') ||
          fileName.endsWith('.gif') ||
          fileName.endsWith('.bmp')
        ) {
          const filePath = `${currentMonitoredFolder}/${file.name}`;
          const stats = await window.electronAPI.stat(filePath);
          if (stats) {
            imageFiles.push({
              name: file.name,
              path: filePath,
              mtime: new Date(stats.mtime),
              size: stats.size
            });
          }
        }
      }
    }
    // Sort by modification time (newest first)
    imageFiles.sort((a, b) => b.mtime - a.mtime);
    // Check if there's a new image
    if (imageFiles.length > 0) {
      const latestImage = imageFiles[0];
      const imageKey = `${latestImage.name}-${latestImage.mtime.getTime()}`;
      // Only update if the image has changed
      if (lastLivePreviewImage !== imageKey) {
        lastLivePreviewImage = imageKey;
        // Update only the live preview thumbnail, not the entire board images
        await updateLivePreviewThumbnail(latestImage);
      }
    } else {
      // No images found, clear the last image
      if (lastLivePreviewImage !== null) {
        lastLivePreviewImage = null;
        await updateLivePreviewThumbnail(null);
      }
    }
  } catch (error) {
    console.error('Error updating live preview:', error);
  }
}
export async function stopLivePreview() {
  if (livePreviewInterval) {
    clearInterval(livePreviewInterval);
    livePreviewInterval = null;
  }
  currentMonitoredFolder = null;
  lastLivePreviewImage = null; // Reset the last image tracking
  // Clear the monitored folder from app state
  AppState.setMonitoredFolder(null);
  // Trigger autosave to persist the change
  try {
    const { triggerAutosave } = await import('../state.js');
    triggerAutosave();
  } catch (error) {
    console.error('Failed to trigger autosave:', error);
  }
  // Remove any existing live preview thumbnails
  const existingLiveThumbs = document.querySelectorAll('.live-preview-thumb');
  existingLiveThumbs.forEach(thumb => thumb.remove());
  // Close the floating image viewer window
  try {
    window.electronAPI.closeImageViewer();
  } catch (error) {
    console.error('Error closing image viewer:', error);
  }
  // Reset the folder button
  const setFolderBtn = document.getElementById('setFolderBtn');
  if (setFolderBtn) {
    setFolderBtn.innerHTML = '<i data-feather="folder"></i>Set Folder';
    setFolderBtn.title = 'Set folder to monitor';
    setFolderBtn.classList.remove('monitoring');
    // Reset the description
    const description = setFolderBtn.parentElement.querySelector(
      '.folder-monitor-description'
    );
    if (description) {
      description.textContent = 'Monitor a folder for new AI-generated images';
      description.style.color = '#72767d';
    }
  }
  if (typeof feather !== 'undefined') {
    feather.replace();
  }
}
