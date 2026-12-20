import { createApp } from 'vue';
import App from '@/App.vue';
import MiniView from '@/components/MiniView.vue';
import { followWindowShape } from '@/services/windowShape';

import '@/styles/theme.scss';
import '@/styles/main.scss';

void followWindowShape();
createApp(location.hash === '#mini' ? MiniView : App).mount('#app');
