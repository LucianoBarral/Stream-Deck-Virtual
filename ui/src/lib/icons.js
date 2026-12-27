import {
  Activity, AppWindow, ArrowLeft, ArrowRight, Bell, Bookmark, Calculator, Calendar, Camera, Clipboard, Clock, Cloud, Code, Copy,
  Cpu, Download, Film, Folder, FolderOpen, Gamepad2, Globe, Hash, Headphones, Heart, House, Image, Keyboard, LayoutGrid, Lightbulb,
  Lock, Mail, MessageCircle, Mic, MicOff, Monitor, Moon, MousePointer, Music, NotebookPen, Palette, Pause, Play, Power, Radio,
  RefreshCw, Rocket, Save, Scissors, Search, Send, Settings, SkipBack, SkipForward, Square, Star, Sun, Terminal, Trash2, Type,
  Undo2, Redo2, Users, Video, Volume1, Volume2, VolumeX, Wifi, Zap, Plus, X, Minus, ChevronUp, ChevronLeft, TriangleAlert,
  SlidersVertical, Upload, CircleDot, Timer, RadioTower,
  MonitorOff, LogOut, RotateCcw, Speaker, AudioLines, Megaphone, Maximize2, Minimize2, Mouse, MousePointerClick, HardDrive, Network, BatteryMedium, Webhook, Eye, EyeOff, Clapperboard, Repeat, Pin, CirclePause, CirclePlay, History, ArrowLeftRight, Sparkles, Trophy, Flame, Coffee, Gift, Smile, PartyPopper, Laugh, ThumbsUp, Phone, PhoneOff, Crosshair, Swords, Map, Brush, SunDim, ScreenShare, Hand, Languages, Bold, Italic, Printer, ZoomIn, ZoomOut, SquarePlus, SquareX, ListMusic, Bluetooth, Plug, Bot, Dices, Skull, Ghost, Shield, Key, Database, GitBranch, Bug, Layers, Aperture, Tv, CloudSun, MapPin, ShoppingCart, FileText, Archive, Link, Share2, Undo, Redo, ArrowUp, ArrowDown, StepForward, Shuffle, VolumeOff, Watch, Joystick, Podcast, Gauge, Volume, VideoOff, LockOpen, CircleStop, HeadphoneOff,
} from 'lucide';

const kebab = (s) => s.replace(/([a-z])([A-Z0-9])/g, '$1-$2').toLowerCase();
const named = (set) => Object.fromEntries(Object.entries(set).map(([k, v]) => [kebab(k), v]));

/** Ícones que o usuário pode escolher. */
export const choices = named({
  AppWindow, FolderOpen, Folder, Globe, House, Search, Mail, MessageCircle, Send, Users, Bell, Calendar, Clock, Bookmark, Star, Heart,
  Play, Pause, Square, SkipBack, SkipForward, Volume1, Volume2, VolumeX, Mic, MicOff, Headphones, Music, Radio, Video, Film, Camera, Image,
  Monitor, Keyboard, MousePointer, Cpu, Activity, Settings, Power, Lock, Wifi, Cloud, Download, RefreshCw, Save, Trash2,
  Copy, Clipboard, Scissors, NotebookPen, Type, Calculator, Code, Terminal, Hash, Palette, LayoutGrid, ArrowLeft, ArrowRight,
  Gamepad2, Rocket, Zap, Lightbulb, Sun, Moon, CircleDot, Timer, RadioTower,
  MonitorOff, LogOut, RotateCcw, Speaker, AudioLines, Megaphone, Maximize2, Minimize2, Mouse, MousePointerClick, HardDrive, Network, BatteryMedium, Webhook, Eye, EyeOff, Clapperboard, Repeat, Pin, CirclePause, CirclePlay, History, ArrowLeftRight, Sparkles, Trophy, Flame, Coffee, Gift, Smile, PartyPopper, Laugh, ThumbsUp, Phone, PhoneOff, Crosshair, Swords, Map, Brush, SunDim, ScreenShare, Hand, Languages, Bold, Italic, Printer, ZoomIn, ZoomOut, SquarePlus, SquareX, ListMusic, Bluetooth, Plug, Bot, Dices, Skull, Ghost, Shield, Key, Database, GitBranch, Bug, Layers, Aperture, Tv, CloudSun, MapPin, ShoppingCart, FileText, Archive, Link, Share2, Undo, Redo, ArrowUp, ArrowDown, StepForward, Shuffle, VolumeOff, Watch, Joystick, Podcast, Gauge, Volume, VideoOff, LockOpen, CircleStop, HeadphoneOff,
});

export const icons = {
  ...choices,
  ...named({ Undo2, Redo2, Plus, X, Minus, ChevronUp, ChevronLeft, TriangleAlert, SlidersVertical, Gauge, Upload }),
};
