
shm_open_mode_arg.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x20, x21, [sp, #-0xe0]!
               	stp	x29, x30, [sp, #0xd0]
               	add	x29, sp, #0xd0
               	bl	<addr>
               	mov	x2, x0
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	add	x0, sp, #0x10
               	bl	<addr>
               	add	x0, sp, #0x10
               	mov	x1, #0xc2               // =194
               	mov	x2, #0x180              // =384
               	bl	<addr>
               	mov	x20, x0
               	cmp	w20, #0x0
               	b.ge	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0xd0]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, x20
               	add	x1, sp, #0x50
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x21, #0x2               // =2
               	mov	x0, x20
               	bl	<addr>
               	add	x0, sp, #0x10
               	bl	<addr>
               	mov	x0, x21
               	ldp	x29, x30, [sp, #0xd0]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	ldr	w0, [sp, #0x60]
               	and	x0, x0, #0x1ff
               	cmp	w0, #0x180
               	mov	x16, #0x3               // =3
               	csel	x21, x16, xzr, ne
               	b	<addr>
