
scoped_state_loop_dead_arm.aarch64:	file format elf64-littleaarch64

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

<work>:
               	adrp	x1, <page>
               	ldr	x2, [x1, #0x30]
               	add	x0, x2, x0
               	str	x0, [x1, #0x30]
               	ret

<main>:
               	mov	x1, #0x0                // =0
               	mov	x0, #0x3                // =3
               	adrp	x6, <page>
               	adrp	x3, <page>
               	ldr	x4, [x6, #0x10]
               	mov	x2, x1
               	cbz	w0, <addr>
               	ldr	x5, [x3, #0x30]
               	add	x5, x5, x4
               	str	x5, [x3, #0x30]
               	add	x2, x2, #0x1
               	cmp	w0, #0x2
               	b.lo	<addr>
               	cmp	w0, #0x3
               	b.lo	<addr>
               	ldr	x0, [x6, #0x10]
               	cmp	x4, x0
               	b.ne	<addr>
               	mov	x0, x1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, x1
               	cmp	x2, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	mov	x0, #0x0                // =0
               	ret
