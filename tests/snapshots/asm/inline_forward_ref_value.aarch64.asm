
inline_forward_ref_value.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<compute>:
               	add	x1, x0, #0x1
               	sxtw	x2, w1
               	cbz	x0, <addr>
               	adds	x0, x0, #0x64
               	b.ne	<addr>
               	mov	x0, #-0x1               // =-1
               	ret
               	lsl	x0, x0, #1
               	adrp	x3, <page>
               	add	x4, x0, #0x1
               	str	w4, [x3, #0x20]
               	add	x0, x0, x1
               	add	x0, x0, x2
               	ret
               	mov	x0, #-0x2               // =-2
               	ret

<main>:
               	adrp	x0, <page>
               	mov	x1, #0xd3               // =211
               	str	w1, [x0, #0x20]
               	mov	x0, #0x0                // =0
               	ret
