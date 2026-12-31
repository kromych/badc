
global_member_array_decay_pointer_init.aarch64:	file format elf64-littleaarch64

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

<main>:
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xb                // =11
               	str	w1, [x0]
               	mov	x1, #0x16               // =22
               	str	w1, [x0, #0xc]
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	ldrsw	x0, [x1]
               	cmp	w0, #0xb
               	b.ne	<addr>
               	ldrsw	x0, [x1, #0xc]
               	cmp	w0, #0x16
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	mov	x1, #0x21               // =33
               	str	w1, [x0]
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	cmp	x1, x0
               	b.ne	<addr>
               	ldrsw	x0, [x1]
               	cmp	w0, #0x21
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	mov	x0, #0x0                // =0
               	ret
