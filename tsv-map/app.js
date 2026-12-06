/**
 * TSV Map Web App
 * Loads TSV data with coordinate columns and displays pins on a Leaflet map
 * using basemap.at tile layers.
 */

// ============================================================================
// Configuration
// ============================================================================

// All layers use the new Wien endpoint (mapsneu.wien.gv.at)
// Layer names and URLs from: https://mapsneu.wien.gv.at/basemapneu/1.0.0/WMTSCapabilities.xml
const BASEMAP_LAYERS = {
    basemap: {
        name: 'basemap.at (Standard)',
        url: 'https://mapsneu.wien.gv.at/basemap/geolandbasemap/normal/google3857/{z}/{y}/{x}.png',
        attribution: 'Datenquelle: <a href="https://www.basemap.at">basemap.at</a>'
    },
    grau: {
        name: 'basemap.at (Grau)',
        url: 'https://mapsneu.wien.gv.at/basemap/bmapgrau/normal/google3857/{z}/{y}/{x}.png',
        attribution: 'Datenquelle: <a href="https://www.basemap.at">basemap.at</a>'
    },
    overlays: {
        name: 'basemap.at (Overlays)',
        url: 'https://mapsneu.wien.gv.at/basemap/bmapoverlay/normal/google3857/{z}/{y}/{x}.png',
        attribution: 'Datenquelle: <a href="https://www.basemap.at">basemap.at</a>'
    },
    highdpi: {
        name: 'basemap.at (High DPI)',
        url: 'https://mapsneu.wien.gv.at/basemap/bmaphidpi/normal/google3857/{z}/{y}/{x}.jpeg',
        attribution: 'Datenquelle: <a href="https://www.basemap.at">basemap.at</a>'
    },
    orthofoto: {
        name: 'basemap.at (Orthofoto)',
        url: 'https://mapsneu.wien.gv.at/basemap/bmaporthofoto30cm/normal/google3857/{z}/{y}/{x}.jpeg',
        attribution: 'Datenquelle: <a href="https://www.basemap.at">basemap.at</a>'
    }
};

// ============================================================================
// State
// ============================================================================

const state = {
    map: null,
    markers: [],
    currentLayer: 'basemap',
    data: null,
    latCol: null,
    lngCol: null,
    controlPanelVisible: true
};

// ============================================================================
// DOM Elements
// ============================================================================

const elements = {
    mapContainer: document.getElementById('map'),
    menuToggle: document.getElementById('menu-toggle'),
    controlPanel: document.getElementById('control-panel'),
    tabUpload: document.getElementById('tab-upload'),
    tabText: document.getElementById('tab-text'),
    uploadTab: document.getElementById('upload-tab'),
    textTab: document.getElementById('text-tab'),
    fileUpload: document.getElementById('file-upload'),
    fileUploadLabel: document.querySelector('.file-upload-label'),
    tsvText: document.getElementById('tsv-text'),
    layerSelector: document.getElementById('layer-selector'),
    previewContainer: document.getElementById('preview-container'),
    previewEmpty: document.getElementById('preview-empty'),
    previewTableContainer: document.getElementById('preview-table-container'),
    previewTable: document.getElementById('preview-table'),
    coordsInfo: document.getElementById('coords-info'),
    clearBtn: document.getElementById('clear-btn'),
    fitBtn: document.getElementById('fit-btn'),
    statusBar: document.getElementById('status-bar'),
    statusText: document.getElementById('status-text'),
    tabUploadBtn: document.getElementById('tab-upload'),
    tabTextBtn: document.getElementById('tab-text')
};

// ============================================================================
// Initialization
// ============================================================================

document.addEventListener('DOMContentLoaded', () => {
    initMap();
    initEventListeners();
    updateStatus('Ready. Upload a TSV file or paste TSV text.');
});

function initMap() {
    state.map = L.map('map', {
        center: [48.2082, 16.3738],
        zoom: 12,
        minZoom: 2,
        maxZoom: 19,
        attributionControl: false
    });

    addLayerToMap(state.currentLayer);

    L.control.attribution({
        position: 'bottomright',
        prefix: false
    }).addTo(state.map);
}

function addLayerToMap(layerKey) {
    const layerConfig = BASEMAP_LAYERS[layerKey];
    if (state.currentLayer) {
        const existingLayer = state.map._layers[Object.keys(state.map._layers).find(k => 
            state.map._layers[k] instanceof L.TileLayer
        )];
        if (existingLayer) {
            state.map.removeLayer(existingLayer);
        }
    }
    
    const layer = L.tileLayer(layerConfig.url, {
        attribution: layerConfig.attribution
    });
    
    layer.addTo(state.map);
    state.currentLayer = layerKey;
}

function initEventListeners() {
    elements.menuToggle.addEventListener('click', toggleControlPanel);
    elements.tabUploadBtn.addEventListener('click', () => switchTab('upload'));
    elements.tabTextBtn.addEventListener('click', () => switchTab('text'));
    elements.fileUpload.addEventListener('change', handleFileUpload);
    elements.fileUploadLabel.addEventListener('click', () => elements.fileUpload.click());
    elements.tsvText.addEventListener('input', debounce(handleTextInput, 500));
    elements.layerSelector.addEventListener('change', (e) => {
        const layerKey = e.target.value;
        addLayerToMap(layerKey);
        updateStatus(`Switched to ${BASEMAP_LAYERS[layerKey].name}`);
    });
    elements.clearBtn.addEventListener('click', clearAll);
    elements.fitBtn.addEventListener('click', fitToMarkers);
}

// ============================================================================
// Control Panel
// ============================================================================

function toggleControlPanel() {
    state.controlPanelVisible = !state.controlPanelVisible;
    elements.controlPanel.classList.toggle('hidden', !state.controlPanelVisible);
    elements.menuToggle.innerHTML = state.controlPanelVisible 
        ? '<i class="fas fa-bars"></i>'
        : '<i class="fas fa-chevron-right"></i>';
}

function switchTab(tabName) {
    elements.tabUploadBtn.classList.toggle('active', tabName === 'upload');
    elements.tabTextBtn.classList.toggle('active', tabName === 'text');
    elements.uploadTab.classList.toggle('active', tabName === 'upload');
    elements.textTab.classList.toggle('active', tabName === 'text');
    updateStatus('');
}

// ============================================================================
// TSV Parsing
// ============================================================================

function parseTSV(content) {
    const lines = content.split(/\r?\n/);
    const nonEmptyLines = lines.filter(line => line.trim().length > 0);
    
    if (nonEmptyLines.length < 1) {
        return { headers: [], rows: [] };
    }
    
    const headers = parseTSVLine(nonEmptyLines[0]);
    const rows = nonEmptyLines.slice(1).map(parseTSVLine);
    
    return { headers, rows };
}

function parseTSVLine(line) {
    return line.split('\t').map(cell => {
        return cell
            .replace(/\\t/g, '\t')
            .replace(/\\n/g, '\n')
            .replace(/\\r/g, '\r')
            .replace(/\\\\/g, '\\')
            .trim();
    });
}

function readFileContent(file) {
    return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result);
        reader.onerror = () => reject(new Error('Failed to read file'));
        reader.readAsText(file);
    });
}

// ============================================================================
// Coordinate Detection
// ============================================================================

function findColumn(headers, name) {
    const lowerName = name.toLowerCase();
    for (let i = 0; i < headers.length; i++) {
        if (headers[i].toLowerCase() === lowerName) {
            return i;
        }
    }
    return -1;
}

function detectCoordinateColumns(headers) {
    let latCol = findColumn(headers, 'latitude');
    let lngCol = findColumn(headers, 'longitude');
    
    if (latCol !== -1 && lngCol !== -1) {
        return { lat: latCol, lng: lngCol };
    }
    
    const aliases = {
        lat: ['lat', 'latitude'],
        lng: ['lng', 'lon', 'longitude']
    };
    
    for (const alias of aliases.lat) {
        latCol = findColumn(headers, alias);
        if (latCol !== -1) break;
    }
    
    for (const alias of aliases.lng) {
        lngCol = findColumn(headers, alias);
        if (lngCol !== -1) break;
    }
    
    return { lat: latCol, lng: lngCol };
}

// ============================================================================
// Coordinate Parsing
// ============================================================================

function parseCoordinate(value, isLat = true) {
    if (value === null || value === undefined || value.trim() === '') {
        return null;
    }
    
    let text = String(value).trim();
    if (/^-?\d+,\d+$/.test(text)) {
        text = text.replace(',', '.');
    }
    
    const num = parseFloat(text);
    if (isNaN(num)) {
        return null;
    }
    
    if (isLat && (num < -90 || num > 90)) {
        return null;
    }
    if (!isLat && (num < -180 || num > 180)) {
        return null;
    }
    
    return num;
}

// ============================================================================
// Data Handling
// ============================================================================

async function handleFileUpload(e) {
    const file = e.target.files[0];
    if (!file) return;

    try {
        updateStatus(`Loading ${file.name}...`);
        const content = await readFileContent(file);
        processTSVContent(content, file.name);
    } catch (error) {
        updateStatus(`Error: ${error.message}`);
    } finally {
        e.target.value = '';
    }
}

function handleTextInput() {
    const content = elements.tsvText.value;
    if (content.trim().length === 0) {
        clearAll();
        return;
    }
    processTSVContent(content, 'text input');
}

function processTSVContent(content, source) {
    try {
        const data = parseTSV(content);
        
        if (data.headers.length === 0) {
            throw new Error('No headers found in TSV data');
        }
        
        if (data.rows.length === 0) {
            throw new Error('No data rows found in TSV data');
        }
        
        const coords = detectCoordinateColumns(data.headers);
        
        if (coords.lat === null || coords.lat === -1 || coords.lng === null || coords.lng === -1) {
            throw new Error(`No valid latitude/longitude columns detected. Headers: [${data.headers.join(', ')}]. Expected columns named: latitude, longitude, lat, lng, or lon.`);
        }
        
        state.data = data;
        state.latCol = coords.lat;
        state.lngCol = coords.lng;
        
        clearMarkers();
        addMarkersFromData();
        updatePreview();
        updateCoordsInfo(coords);
        fitToMarkers();
        
        updateStatus(`Loaded ${data.rows.length} pins from ${source}`);
        
    } catch (error) {
        updateStatus(`Error: ${error.message}`);
        clearMarkers();
        updatePreview();
    }
}

// ============================================================================
// Markers
// ============================================================================

function clearMarkers() {
    state.markers.forEach(marker => state.map.removeLayer(marker));
    state.markers = [];
}

function addMarkersFromData() {
    if (!state.data || state.latCol === null || state.latCol === -1 || state.lngCol === null || state.lngCol === -1) {
        return;
    }
    
    const { headers, rows } = state.data;
    
    rows.forEach((row, rowIndex) => {
        const lat = parseCoordinate(row[state.latCol], true);
        const lng = parseCoordinate(row[state.lngCol], false);
        
        if (lat === null || lng === null) {
            return;
        }
        
        const marker = L.circleMarker([lat, lng], {
            radius: 6,
            color: '#d33',
            weight: 1,
            fillColor: '#d33',
            fillOpacity: 0.6
        }).addTo(state.map);
        
        let popupContent = `<b>Row ${rowIndex + 1}</b><br>`;
        row.forEach((cell, colIndex) => {
            const header = headers[colIndex] || `Column ${colIndex}`;
            popupContent += `${header}: ${cell}<br>`;
        });
        
        marker.bindPopup(popupContent);
        state.markers.push(marker);
    });
}

function fitToMarkers() {
    if (state.markers.length === 0) return;
    
    if (state.markers.length === 1) {
        state.map.setView(state.markers[0].getLatLng(), 14);
    } else {
        const group = new L.featureGroup(state.markers);
        state.map.fitBounds(group.getBounds().pad(0.5));
    }
}

// ============================================================================
// Preview
// ============================================================================

function updatePreview() {
    if (!state.data || state.data.rows.length === 0) {
        elements.previewEmpty.classList.remove('hidden');
        elements.previewTableContainer.classList.add('hidden');
        return;
    }
    
    elements.previewEmpty.classList.add('hidden');
    elements.previewTableContainer.classList.remove('hidden');
    
    const { headers, rows } = state.data;
    
    let html = '<table><thead><tr>';
    headers.forEach(h => {
        html += `<th>${escapeHtml(h)}</th>`;
    });
    html += '</tr></thead><tbody>';
    
    const previewRows = rows.slice(0, 10);
    previewRows.forEach((row, idx) => {
        html += '<tr>';
        row.forEach(cell => {
            html += `<td>${escapeHtml(cell)}</td>`;
        });
        html += '</tr>';
    });
    
    if (rows.length > 10) {
        html += `<tr><td colspan="${headers.length}" style="text-align: center; color: var(--text-muted);">... and ${rows.length - 10} more rows</td></tr>`;
    }
    
    html += '</tbody></table>';
    elements.previewTable.innerHTML = html;
}

function updateCoordsInfo({ lat, lng }) {
    const latHeader = state.data?.headers[lat] || `Column ${lat}`;
    const lngHeader = state.data?.headers[lng] || `Column ${lng}`;
    elements.coordsInfo.textContent = `Coordinates: ${latHeader} / ${lngHeader}`;
}

// ============================================================================
// Actions
// ============================================================================

function clearAll() {
    clearMarkers();
    state.data = null;
    state.latCol = null;
    state.lngCol = null;
    elements.tsvText.value = '';
    elements.fileUpload.value = '';
    updatePreview();
    elements.coordsInfo.textContent = '';
    updateStatus('All data cleared');
}

// ============================================================================
// Utilities
// ============================================================================

function updateStatus(message) {
    elements.statusText.textContent = message;
    elements.statusBar.style.display = message ? 'block' : 'none';
}

function escapeHtml(text) {
    if (text === null || text === undefined) return '';
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
}

function debounce(func, wait) {
    let timeout;
    return function executedFunction(...args) {
        const later = () => {
            clearTimeout(timeout);
            func(...args);
        };
        clearTimeout(timeout);
        timeout = setTimeout(later, wait);
    };
}
