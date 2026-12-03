import { AppState } from '../../state/appState.js';
import { showCenteredWarning, showToast } from '../../utils/index.js';
import {
  getActiveBoard,
  saveBoards,
  schedulePartialSidebarUpdate,
  triggerAutosave
} from '../index.js';
import {
  currentMonitoredFolder,
  renderLivePreviewThumbnail
} from '../images/live-preview.js';

export function createImageThumbnail(imageData, maxSize = 150) {
  return new Promise((resolve, reject) => {
    try {
      if (!imageData || typeof imageData !== 'string') {
        reject(new Error('Invalid image data provided'));
        return;
      }
      if (typeof maxSize !== 'number' || maxSize <= 0) {
        maxSize = 150; // Default fallback
      }
      const canvas = document.createElement('canvas');
      const ctx = canvas.getContext('2d');
      if (!ctx) {
        reject(new Error('Could not get canvas context'));
        return;
      }
      const img = new Image();
      img.onload = () => {
        try {
          // Calculate thumbnail dimensions
          let { width, height } = img;
          if (width <= 0 || height <= 0) {
            reject(new Error('Invalid image dimensions'));
            return;
          }
          const aspectRatio = width / height;
          if (width > height) {
            width = Math.min(width, maxSize);
            height = width / aspectRatio;
          } else {
            height = Math.min(height, maxSize);
            width = height * aspectRatio;
          }
          // Ensure minimum dimensions
          width = Math.max(width, 1);
          height = Math.max(height, 1);
          canvas.width = width;
          canvas.height = height;
          ctx.drawImage(img, 0, 0, width, height);
          resolve(canvas.toDataURL('image/jpeg', 0.8));
        } catch (error) {
          reject(new Error(`Error processing image: ${error.message}`));
        }
      };
      img.onerror = () => {
        reject(new Error('Failed to load image'));
      };
      img.src = imageData;
    } catch (error) {
      reject(new Error(`Error creating thumbnail: ${error.message}`));
    }
  });
}
export function readFileAsDataURL(file) {
  return new Promise((resolve, reject) => {
    try {
      if (!file || !(file instanceof File)) {
        reject(new Error('Invalid file provided'));
        return;
      }
      const reader = new FileReader();
      reader.onload = e => {
        try {
          if (e.target && e.target.result) {
            resolve(e.target.result);
          } else {
            reject(new Error('No result from file reader'));
          }
        } catch (error) {
          reject(new Error(`Error processing file result: ${error.message}`));
        }
      };
      reader.onerror = error => {
        reject(
          new Error(`File read error: ${error.message || 'Unknown error'}`)
        );
      };
      reader.readAsDataURL(file);
    } catch (error) {
      reject(new Error(`Error setting up file reader: ${error.message}`));
    }
  });
}
export function readFileAsArrayBuffer(file) {
  return new Promise((resolve, reject) => {
    try {
      if (!file || !(file instanceof File)) {
        reject(new Error('Invalid file provided'));
        return;
      }
      const reader = new FileReader();
      reader.onload = e => {
        try {
          if (e.target && e.target.result) {
            resolve(new Uint8Array(e.target.result));
          } else {
            reject(new Error('No result from file reader'));
          }
        } catch (error) {
          reject(new Error(`Error processing file result: ${error.message}`));
        }
      };
      reader.onerror = error => {
        reject(
          new Error(`File read error: ${error.message || 'Unknown error'}`)
        );
      };
      reader.readAsArrayBuffer(file);
    } catch (error) {
      reject(new Error(`Error setting up file reader: ${error.message}`));
    }
  });
}
export function dataURLToBuffer(dataURL) {
  const base64 = dataURL.split(',')[1];
  const binaryString = atob(base64);
  const bytes = new Uint8Array(binaryString.length);
  for (let i = 0; i < binaryString.length; i++) {
    bytes[i] = binaryString.charCodeAt(i);
  }
  return bytes;
}
// Validate and cleanup missing images
async function validateAndCleanupImages(board) {
  if (!board || !board.images || !Array.isArray(board.images)) {
    return 0;
  }
  const validImages = [];
  let removedCount = 0;
  for (const image of board.images) {
    try {
      // Check if the image file exists
      const exists = await window.electronAPI.stat(image.path);
      if (exists) {
        validImages.push(image);
      } else {
        removedCount++;
      }
    } catch (error) {
      removedCount++;
    }
  }
  if (removedCount > 0) {
    board.images = validImages;
    await saveBoards();
    triggerAutosave();
    showToast(
      `Removed ${removedCount} missing image${removedCount === 1 ? '' : 's'}`,
      'info'
    );
  }
  return validImages.length;
}
// Reference image selection and display logic
export async function handleReferenceImageUpload() {
  if (!window.electronAPI || !window.electronAPI.openImageDialog) {
    showToast('File picker API not available', 'error');
    return;
  }
  const result = await window.electronAPI.openImageDialog();
  if (result.canceled || !result.filePaths || !result.filePaths.length) {
    return;
  }
  const activeBoard = getActiveBoard();
  if (!activeBoard) {
    showToast('Please select a board first', 'error');
    return;
  }
  if (!activeBoard.images) {
    activeBoard.images = [];
  }
  // Validate and cleanup missing images before checking count
  const validImageCount = await validateAndCleanupImages(activeBoard);
  const maxImages = 6;
  const newImageCount = result.filePaths.length;
  if (validImageCount >= maxImages) {
    showCenteredWarning(
      `This board already has the maximum of ${maxImages} images. Please remove one before adding more.`
    );
    return;
  }
  if (validImageCount + newImageCount > maxImages) {
    const remainingSlots = maxImages - validImageCount;
    showCenteredWarning(
      `You can only add ${remainingSlots} more image${remainingSlots === 1 ? '' : 's'} to this board (max ${maxImages} total). Please select fewer images or remove some existing ones first.`
    );
    return;
  }
  // Process each selected image
  for (const filePath of result.filePaths) {
    let loadingThumb = null;
    try {
      const imageId = `img-${Date.now()}-${Math.random().toString(36).substr(2, 9)}`;
      const originalFilename = filePath.split(/[/\\]/).pop();

      // Show loading indicator in the UI
      const container = document.getElementById('referenceImagesContainer');
      if (container) {
        loadingThumb = document.createElement('div');
        loadingThumb.className = 'reference-image-thumb loading-thumb';
        loadingThumb.style.width = '120px';
        loadingThumb.style.height = '120px';
        loadingThumb.style.minWidth = '120px';
        loadingThumb.style.minHeight = '120px';
        loadingThumb.style.maxWidth = '120px';
        loadingThumb.style.maxHeight = '120px';
        loadingThumb.style.overflow = 'hidden';
        loadingThumb.style.borderRadius = '8px';
        loadingThumb.style.display = 'flex';
        loadingThumb.style.alignItems = 'center';
        loadingThumb.style.justifyContent = 'center';
        loadingThumb.style.background = 'var(--bg-input)';
        loadingThumb.style.border = '1px solid var(--border-subtle)';
        loadingThumb.innerHTML = `
          <div style="text-align: center; color: var(--text-secondary);">
            <div style="width: 32px; height: 32px; border: 3px solid var(--border-subtle); border-top-color: var(--accent-primary); border-radius: 50%; animation: spin 1s linear infinite; margin: 0 auto 8px;"></div>
            <div style="font-size: 11px;">Loading...</div>
            <div style="font-size: 10px; color: var(--text-muted); margin-top: 4px; max-width: 100px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">${originalFilename}</div>
          </div>
        `;

        // Add to grid if it exists, otherwise append directly
        const imagesGrid = container.querySelector('.reference-images-grid');
        if (imagesGrid) {
          imagesGrid.appendChild(loadingThumb);
        } else {
          // Create grid if it doesn't exist
          const grid = document.createElement('div');
          grid.className = 'reference-images-grid';
          grid.appendChild(loadingThumb);
          container.appendChild(grid);
        }
      }

      // Read the image file
      showToast(`Processing image: ${originalFilename}...`, 'info');
      const imageBuffer = await window.electronAPI.loadImageFile(filePath);
      if (!imageBuffer) {
        if (loadingThumb) loadingThumb.remove();
        showToast(`Failed to read image: ${originalFilename}`, 'error');
        continue;
      }

      // Get file extension
      const extension = originalFilename.split('.').pop() || 'png';
      const newFilename = `${imageId}.${extension}`;

      // Copy image to app directory for portability
      showToast(`Saving image: ${originalFilename}...`, 'info');
      const saveResult = await window.electronAPI.saveBoardImage(
        activeBoard.id,
        Array.from(new Uint8Array(imageBuffer)),
        newFilename
      );

      if (!saveResult || !saveResult.success) {
        if (loadingThumb) loadingThumb.remove();
        showToast(`Failed to save image: ${originalFilename}`, 'error');
        continue;
      }

      // Create image object with relative path
      const imageObj = {
        id: imageId,
        filename: originalFilename,
        path: saveResult.relativePath, // Relative path for portability
        addedAt: new Date().toISOString()
      };

      activeBoard.images.push(imageObj);

      // Remove loading indicator - the image will appear when renderBoardImages is called
      if (loadingThumb) loadingThumb.remove();
      showToast(`Added reference image: ${originalFilename}`, 'success');
    } catch (error) {
      console.error('Error processing image:', error);
      showToast(`Error adding image: ${error.message}`, 'error');
      // Remove loading indicator on error
      if (loadingThumb) loadingThumb.remove();
    }
  }
  await saveBoards();
  triggerAutosave();
  // Re-render board images to show the newly added images
  await renderBoardImages();
  if (activeBoard) {
    schedulePartialSidebarUpdate(activeBoard.id);
  }
}
// Render reference image thumbnails for the current board
export async function renderBoardImages() {
  const activeBoard = getActiveBoard();
  const container = document.getElementById('referenceImagesContainer');
  if (!container) return;
  container.innerHTML = '';

  // Validate and cleanup missing images before rendering
  if (activeBoard && activeBoard.images && activeBoard.images.length > 0) {
    await validateAndCleanupImages(activeBoard);
  }

  // Show board images if any exist
  if (
    activeBoard &&
    Array.isArray(activeBoard.images) &&
    activeBoard.images.length > 0
  ) {
    // Create grid container for images
    const imagesGrid = document.createElement('div');
    imagesGrid.className = 'reference-images-grid';

    // Show up to 6 images
    for (const imageObj of activeBoard.images.slice(0, 6)) {
      const thumbDiv = document.createElement('div');
      thumbDiv.className = 'reference-image-thumb';
      thumbDiv.title = imageObj.filename;
      // Ensure thumbnail has fixed dimensions
      thumbDiv.style.width = '120px';
      thumbDiv.style.height = '120px';
      thumbDiv.style.minWidth = '120px';
      thumbDiv.style.minHeight = '120px';
      thumbDiv.style.maxWidth = '120px';
      thumbDiv.style.maxHeight = '120px';
      thumbDiv.style.overflow = 'hidden';
      thumbDiv.style.borderRadius = '8px';

      const img = document.createElement('img');
      // Handle both relative (new) and absolute (legacy) paths
      let imageSrc = '';
      if (imageObj.path && imageObj.path.startsWith('snippets/')) {
        // Relative path - load via IPC and create blob URL
        try {
          const imageData = await window.electronAPI.loadImage(imageObj.path);
          if (imageData && Array.isArray(imageData) && imageData.length > 0) {
            // Convert array to Uint8Array
            const uint8Array = new Uint8Array(imageData);
            // Determine MIME type from filename
            const ext =
              imageObj.filename.split('.').pop()?.toLowerCase() || 'png';
            const mimeTypes = {
              png: 'image/png',
              jpg: 'image/jpeg',
              jpeg: 'image/jpeg',
              gif: 'image/gif',
              webp: 'image/webp',
              bmp: 'image/bmp'
            };
            const mimeType = mimeTypes[ext] || 'image/png';
            const blob = new Blob([uint8Array], { type: mimeType });
            imageSrc = URL.createObjectURL(blob);
          } else {
            // Fallback: try file:// protocol (may not work for relative paths)
            imageSrc = `file:///${imageObj.path.replace(/\\/g, '/')}`;
          }
        } catch (e) {
          console.warn(
            'Error loading relative path image, trying fallback:',
            e
          );
          // Fallback: try file:// protocol
          imageSrc = `file:///${imageObj.path.replace(/\\/g, '/')}`;
        }
      } else {
        // Absolute path (legacy) - use as-is
        const path = imageObj.path || imageObj.imagePath || '';
        imageSrc = `file://${path.replace(/\\/g, '/')}`;
      }
      // Set image styling to ensure it fits within the thumbnail container
      img.style.width = '100%';
      img.style.height = '100%';
      img.style.objectFit = 'cover';
      img.style.display = 'block';
      img.src = imageSrc;
      img.alt = imageObj.filename;
      img.onerror = () => {
        img.src = '';
        img.alt = 'Missing Image';
        thumbDiv.innerHTML =
          '<div style="width:100%;height:100%;display:flex;align-items:center;justify-content:center;color:#888;font-size:12px;background:#eee;">Missing Image</div>';
      };
      thumbDiv.appendChild(img);
      // Add controls overlay
      const controlsOverlay = document.createElement('div');
      controlsOverlay.className = 'controls-overlay';
      // Expand button (top)
      const expandBtn = document.createElement('button');
      expandBtn.innerHTML = '<i data-feather="maximize-2"></i>';
      expandBtn.title = 'Expand image';
      expandBtn.onclick = e => {
        e.stopPropagation();
        viewFullImage(imageObj.id);
      };
      // Remove button (bottom)
      const removeBtn = document.createElement('button');
      removeBtn.innerHTML = '<i data-feather="trash-2"></i>';
      removeBtn.title = 'Remove image';
      removeBtn.className = 'remove-btn';
      removeBtn.onclick = async e => {
        e.stopPropagation();
        try {
          await removeReferenceImage(imageObj.id);
          await renderBoardImages(); // Re-render to update the UI
          showToast(`Removed image: ${imageObj.filename}`, 'success');
        } catch (error) {
          console.error('Error removing image:', error);
          showToast('Error removing image', 'error');
        }
      };
      controlsOverlay.appendChild(expandBtn);
      controlsOverlay.appendChild(removeBtn);
      thumbDiv.appendChild(controlsOverlay);
      imagesGrid.appendChild(thumbDiv);
    }

    // Add the grid to the container
    container.appendChild(imagesGrid);
  }
  // Add live preview thumbnail if monitoring a folder
  if (currentMonitoredFolder) {
    // Remove any existing live preview thumbnails first
    const existingLiveThumbs = document.querySelectorAll('.live-preview-thumb');
    existingLiveThumbs.forEach(thumb => thumb.remove());

    // Render live preview in the dedicated container
    const livePreviewContainer = document.getElementById(
      'livePreviewContainer'
    );
    if (livePreviewContainer) {
      await renderLivePreviewThumbnail(livePreviewContainer);
    }
  } else {
    // Clear live preview container if not monitoring
    const livePreviewContainer = document.getElementById(
      'livePreviewContainer'
    );
    if (livePreviewContainer) {
      livePreviewContainer.innerHTML = '';
    }
  }
  // Container visibility is now handled by CSS based on content
  // Replace Feather icons in the newly created controls
  if (typeof feather !== 'undefined') {
    feather.replace();
  }
}

export async function viewFullImage(imageId) {
  const activeBoard = getActiveBoard();
  const image = activeBoard.images?.find(img => img.id === imageId);
  if (!image) return;
  // Create modal overlay
  const overlay = document.createElement('div');
  overlay.className = 'image-viewer-overlay';
  overlay.innerHTML = `
      <div class="image-viewer-content">
        <div class="image-viewer-header">
          <h3>${image.filename}</h3>
          <button data-action="close" title="Close">
            <i data-feather="x"></i>
          </button>
        </div>
        <div class="image-viewer-loading">Loading...</div>
        <div class="image-viewer-info">
          Path: ${image.path}
        </div>
      </div>
    `;
  document.body.appendChild(overlay);
  // Load image using the path property
  let imageSrc = '';
  let blobUrl = null;
  try {
    // Handle both relative (new) and absolute (legacy) paths
    if (image.path && image.path.startsWith('snippets/')) {
      // Relative path - load via IPC and create blob URL
      try {
        const imageData = await window.electronAPI.loadImage(image.path);
        if (imageData && Array.isArray(imageData) && imageData.length > 0) {
          // Convert array to Uint8Array
          const uint8Array = new Uint8Array(imageData);
          const ext = image.filename.split('.').pop()?.toLowerCase() || 'png';
          const mimeTypes = {
            png: 'image/png',
            jpg: 'image/jpeg',
            jpeg: 'image/jpeg',
            gif: 'image/gif',
            webp: 'image/webp',
            bmp: 'image/bmp'
          };
          const mimeType = mimeTypes[ext] || 'image/png';
          const blob = new Blob([uint8Array], { type: mimeType });
          blobUrl = URL.createObjectURL(blob);
          imageSrc = blobUrl;
        } else {
          imageSrc = `file:///${image.path.replace(/\\/g, '/')}`;
        }
      } catch (e) {
        console.warn('Error loading relative path image:', e);
        imageSrc = `file:///${image.path.replace(/\\/g, '/')}`;
      }
    } else {
      // Absolute path (legacy) - use as-is
      const path = image.path || image.imagePath || '';
      imageSrc = `file://${path.replace(/\\/g, '/')}`;
    }
    // Test if the image loads successfully
    const testImg = new Image();
    testImg.onload = () => {
      // Image loaded successfully, replace loading text
      const loadingDiv = overlay.querySelector('.image-viewer-loading');
      loadingDiv.innerHTML = `<img src="${imageSrc}" alt="${image.filename}" style="max-width: 100%; max-height: 70vh; object-fit: contain;">`;
    };
    testImg.onerror = () => {
      // Clean up blob URL if created
      if (blobUrl) {
        URL.revokeObjectURL(blobUrl);
        blobUrl = null;
      }
      // Image failed to load, show error
      console.warn('Failed to load image:', image.path);
      const loadingDiv = overlay.querySelector('.image-viewer-loading');
      loadingDiv.innerHTML = `
          <div style="display: flex; align-items: center; justify-content: center; height: 200px; color: #888; font-size: 16px;">
            <div style="text-align: center;">
              <div style="margin-bottom: 10px;">⚠️</div>
              <div>Image not found</div>
              <div style="font-size: 12px; margin-top: 5px;">${image.filename}</div>
            </div>
          </div>
        `;
    };
    testImg.onload = () => {
      // Image loaded successfully, replace loading text
      const loadingDiv = overlay.querySelector('.image-viewer-loading');
      loadingDiv.innerHTML = `<img src="${imageSrc}" alt="${image.filename}" style="max-width: 100%; max-height: 70vh; object-fit: contain;">`;
    };
    testImg.src = imageSrc;

    // Clean up blob URL when overlay is removed
    overlay.addEventListener('remove', () => {
      if (blobUrl) {
        URL.revokeObjectURL(blobUrl);
      }
    });
  } catch (error) {
    console.warn('Error loading image for', image.filename, ':', error.message);
    const loadingDiv = overlay.querySelector('.image-viewer-loading');
    loadingDiv.innerHTML = `
        <div style="display: flex; align-items: center; justify-content: center; height: 200px; color: #888; font-size: 16px;">
          <div style="text-align: center;">
            <div style="margin-bottom: 10px;">❌</div>
            <div>Error loading image</div>
            <div style="font-size: 12px; margin-top: 5px;">${image.filename}</div>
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
export async function removeReferenceImage(imageId) {
  const activeBoard = getActiveBoard();
  if (!activeBoard || !activeBoard.images) {
    return;
  }

  const imageIndex = activeBoard.images.findIndex(img => img.id === imageId);
  if (imageIndex === -1) {
    return;
  }

  const image = activeBoard.images[imageIndex];

  // Delete image file from app directory if it's a relative path (new format)
  if (image.path && image.path.startsWith('snippets/')) {
    try {
      await window.electronAPI.deleteBoardImage(image.path);
    } catch (error) {
      console.error('Error deleting board image file:', error);
      // Continue with removal even if file deletion fails
    }
  } else if (image.imagePath) {
    // Legacy absolute path handling
    try {
      await window.electronAPI.deleteImage(image.imagePath);
    } catch (error) {
      console.error('Error deleting legacy image file:', error);
    }
  }

  // Remove from board images array
  activeBoard.images.splice(imageIndex, 1);
  await saveBoards();
  triggerAutosave();
  await renderBoardImages();
  // Schedule partial sidebar update for better performance
  schedulePartialSidebarUpdate(activeBoard.id);
  showToast(`Removed image: ${image.filename}`, 'success');
}
export function addImagePreviewToSidebar() {
  // This will be called during sidebar rendering
  document.querySelectorAll('.board-element').forEach(boardElement => {
    const boardId = boardElement.dataset.boardId;
    const board = AppState.getBoards().find(b => b.id === boardId);
    if (board && board.images && board.images.length > 0) {
      // Add image indicator
      const imageIndicator = document.createElement('span');
      imageIndicator.className = 'board-image-indicator';
      imageIndicator.innerHTML = '<i data-feather="image"></i>';
      imageIndicator.title = `${board.images.length} reference image(s)`;
      const boardHeader = boardElement.querySelector('.board-header-left');
      if (boardHeader) {
        boardHeader.appendChild(imageIndicator);
      }
      // Add hover preview
      let previewTimeout;
      boardElement.addEventListener('mouseenter', () => {
        previewTimeout = setTimeout(async () => {
          await showImagePreview(board.images, boardElement);
        }, 500); // 500ms delay
      });
      boardElement.addEventListener('mouseleave', () => {
        clearTimeout(previewTimeout);
        hideImagePreview();
      });
    }
  });
  feather.replace();
}
export async function showImagePreview(images, targetElement) {
  // Remove any existing preview
  hideImagePreview();
  if (!images || images.length === 0) return;
  const preview = document.createElement('div');
  preview.className = 'image-preview-tooltip';
  preview.id = 'imagePreviewTooltip';
  // Create preview container for horizontal layout
  const previewContainer = document.createElement('div');
  previewContainer.className = 'preview-images horizontal-preview';
  // Load thumbnails for all images
  for (const image of images) {
    const imgWrapper = document.createElement('div');
    imgWrapper.className = 'preview-image-wrapper';
    const imgElement = document.createElement('img');
    imgElement.className = 'preview-thumbnail';
    imgElement.alt = image.filename;
    imgElement.title = `${image.filename} - Click to view full size`;
    let imageLoaded = false;
    try {
      // Try to load the full-size original image first for maximum quality
      if (image.imagePath && !imageLoaded) {
        try {
          const originalExists = await window.electronAPI.imageExists(
            image.imagePath
          );
          if (originalExists) {
            try {
              const imageBuffer = await window.electronAPI.loadImage(
                image.imagePath
              );
              const blob = new Blob([imageBuffer], { type: image.type });
              imgElement.src = URL.createObjectURL(blob);
              imageLoaded = true;
            } catch (loadError) {
              console.warn(
                'Failed to load original image for preview:',
                image.filename
              );
            }
          }
        } catch (checkError) {
          console.warn(
            'Could not check if original image exists for preview:',
            image.filename
          );
        }
      }
      // Fall back to thumbnail if original didn't load
      if (image.thumbnailPath && !imageLoaded) {
        try {
          const thumbnailExists = await window.electronAPI.imageExists(
            image.thumbnailPath
          );
          if (thumbnailExists) {
            try {
              const thumbnailBuffer = await window.electronAPI.loadImage(
                image.thumbnailPath
              );
              const blob = new Blob([thumbnailBuffer], { type: image.type });
              imgElement.src = URL.createObjectURL(blob);
              imageLoaded = true;
            } catch (loadError) {
              console.warn(
                'Failed to load thumbnail for preview:',
                image.filename
              );
            }
          }
        } catch (checkError) {
          console.warn(
            'Could not check if thumbnail exists for preview:',
            image.filename
          );
        }
      }
      // Fallback to old data URL format
      if (image.thumbnail && !imageLoaded) {
        imgElement.src = image.thumbnail;
        imageLoaded = true;
      }
      // Final fallback to placeholder
      if (!imageLoaded) {
        console.warn(
          'No valid image source found for preview:',
          image.filename
        );
        imgElement.src =
          'data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iMjUwIiBoZWlnaHQ9IjI1MCIgeG1sbnM9Imh0dHA6Ly93d3cudzMub3JnLzIwMDAvc3ZnIj48cmVjdCB3aWR0aD0iMjUwIiBoZWlnaHQ9IjI1MCIgZmlsbD0iI2Y4ZjlmYSIgc3Ryb2tlPSIjZGVlMmU2IiBzdHJva2Utd2lkdGg9IjIiLz48dGV4dCB4PSIxMjUiIHk9IjEwNSIgZm9udC1mYW1pbHk9IkFyaWFsIiBmb250LXNpemU9IjE4IiBmaWxsPSIjOTk5IiB0ZXh0LWFuY2hvcj0ibWlkZGxlIj5JbWFnZTwvdGV4dD48dGV4dCB4PSIxMjUiIHk9IjEzMCIgZm9udC1mYW1pbHk9IkFyaWFsIiBmb250LXNpemU9IjE4IiBmaWxsPSIjOTk5IiB0ZXh0LWFuY2hvcj0ibWlkZGxlIj5Ob3QgRm91bmQ8L3RleHQ+PC9zdmc+';
      }
    } catch (error) {
      console.warn(
        'Unexpected error loading image for preview:',
        image.filename,
        ':',
        error.message
      );
      imgElement.src =
        'data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iMjUwIiBoZWlnaHQ9IjI1MCIgeG1sbnM9Imh0dHA6Ly93d3cudzMub3JnLzIwMDAvc3ZnIj48cmVjdCB3aWR0aD0iMjUwIiBoZWlnaHQ9IjI1MCIgZmlsbD0iI2ZmZTZlNiIgc3Ryb2tlPSIjZmJiZGJkIiBzdHJva2Utd2lkdGg9IjIiLz48dGV4dCB4PSIxMjUiIHk9IjEwNSIgZm9udC1mYW1pbHk9IkFyaWFsIiBmb250LXNpemU9IjE4IiBmaWxsPSIjZDk1MzRmIiB0ZXh0LWFuY2hvcj0ibWlkZGxlIj5FcnJvcjwvdGV4dD48dGV4dCB4PSIxMjUiIHk9IjEzMCIgZm9udC1mYW1pbHk9IkFyaWFsIiBmb250LXNpemU9IjE4IiBmaWxsPSIjZDk1MzRmIiB0ZXh0LWFuY2hvcj0ibWlkZGxlIj5Mb2FkaW5nPC90ZXh0Pjx0ZXh0IHg9IjEyNSIgeT0iMTU1IiBmb250LWZhbWlseT0iQXJpYWwiIGZvbnQtc2l6ZT0iMTgiIGZpbGw9IiNkOTUzNGYiIHRleHQtYW5jaG9yPSJtaWRkbGUiPkltYWdlPC90ZXh0Pjwvc3ZnPic=';
    }
    // Add click handler to view full image
    imgElement.style.cursor = 'pointer';
    imgElement.addEventListener('click', e => {
      e.stopPropagation();
      hideImagePreview(); // Hide the preview first
      viewFullImage(image.id); // Then show the full image
    });
    imgWrapper.appendChild(imgElement);
    previewContainer.appendChild(imgWrapper);
  }
  preview.appendChild(previewContainer);
  // Add image count info
  const imageInfo = document.createElement('div');
  imageInfo.className = 'preview-image-info horizontal-info';
  imageInfo.innerHTML = `
      <div class="preview-count-info">${images.length} image${images.length > 1 ? 's' : ''}</div>
    `;
  preview.appendChild(imageInfo);
  // Position the preview
  const rect = targetElement.getBoundingClientRect();
  preview.style.left = `${rect.right + 10}px`;
  preview.style.top = `${rect.top}px`;
  document.body.appendChild(preview);
}
export function hideImagePreview() {
  const preview = document.getElementById('imagePreviewTooltip');
  if (preview) {
    // Clean up object URLs to prevent memory leaks
    const images = preview.querySelectorAll('img');
    images.forEach(img => {
      if (img.src && img.src.startsWith('blob:')) {
        URL.revokeObjectURL(img.src);
      }
    });
    preview.remove();
  }
}
