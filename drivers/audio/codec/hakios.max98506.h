/*
 * The speaker amplifier of the Galaxy S8/Note8 (Maxim MAX98506) as this port drives it:
 * drivers/audio/codec/hakios.max98506.c. It is an I2C amplifier fed by ABOX UAIF4; the
 * driver registers itself with the ABOX as an amp.
 */
#ifndef _SYS_HAKIOS_MAX98506_H_
#define _SYS_HAKIOS_MAX98506_H_

/* Boot-args: max98506=N, max98506_gain=G, max98506_boost=B (see the driver's header). */
void hakios_max98506_init(void);
/* Stop the amp before the loader takes the screen back (called at exit). */
void hakios_max98506_quiesce(void);
/* The last diagnostic line, for the boot log. */
const char *hakios_max98506_diag(void);

#endif /* _SYS_HAKIOS_MAX98506_H_ */
