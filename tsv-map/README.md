# TSV Map Web App

A web application that displays pins on a map from TSV data. Built with Leaflet and basemap.at tile layers.

## Features

- **TSV Input**: Upload a TSV file or paste TSV text directly
- **Auto-Detection**: Automatically detects latitude/longitude columns from headers
- **Multiple Tile Layers**: Choose from different basemap.at tile layers
- **Full-Screen Map**: Map takes up the entire window
- **Toggleable Controls**: Show/hide the control panel with a menu button
- **Preview**: See a preview of your data before it appears on the map
- **Responsive**: Works on desktop and mobile devices

## Supported Coordinate Columns

The app auto-detects latitude and longitude columns by matching header names (case-insensitive):

- Latitude: `lat`, `latitude`
- Longitude: `lng`, `lon`, `longitude`

Examples of valid headers:
- `lat, lng`
- `latitude, longitude`
- `Lat, Long`

## Usage

1. **Upload a TSV file**: Click "Choose TSV File" and select your file
2. **Or paste TSV text**: Switch to the "Text" tab and paste your TSV data
3. **Select a tile layer**: Choose from different basemap.at layers
4. **View the map**: Pins will automatically appear at the detected coordinates
5. **Toggle controls**: Click the menu button (hamburger icon) to show/hide controls
6. **Zoom to fit**: Click "Zoom to Fit" to center the map on all pins
7. **Clear all**: Click "Clear All" to remove all data and start over

## TSV Format

Your TSV file should have:
- First row: Column headers (required)
- Subsequent rows: Data
- Tab-separated values
- One row per pin

Example:

```tsv
name	lat	lng	city
Stephansdom	48.2083	16.3731	Vienna
Schonbrunn	48.1845	16.3129	Vienna
```

## Tile Layers

Available basemap.at tile layers:

- **basemap**: Standard basemap
- **grau**: Grayscale basemap
- **overlays**: Overlay layer
- **highdpi**: High DPI basemap
- **orthofoto**: Aerial photography

## Browser Compatibility

- Chrome
- Firefox
- Safari
- Edge
- Modern mobile browsers

## Files

- `index.html`: Main HTML structure
- `style.css`: Styles and layout
- `app.js`: Application logic and map handling
- `README.md`: This documentation

## Technologies

- [Leaflet](https://leafletjs.com/): Interactive maps
- [basemap.at](https://basemap.at/): Austrian basemap tile service
- [Font Awesome](https://fontawesome.com/): Icons
