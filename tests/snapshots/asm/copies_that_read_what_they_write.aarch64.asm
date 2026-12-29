
copies_that_read_what_they_write.aarch64:	file format elf64-littleaarch64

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

<next_element>:
               	mov	x1, #0x3                // =3
               	mov	x2, #0x4                // =4
               	stp	x1, x2, [x0, #0x10]
               	add	x1, x0, #0x10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	ldr	x1, [x0]
               	mov	x2, #0x64               // =100
               	ldr	x0, [x0, #0x8]
               	madd	x0, x1, x2, x0
               	ret

<down>:
               	mov	x2, #0xb                // =11
               	mov	x3, #0xc                // =12
               	mov	x1, #0xd                // =13
               	str	x1, [x0, #0x18]
               	stp	x2, x3, [x0]
               	str	x1, [x0, #0x10]
               	ret

<up>:
               	mov	x1, #0xa                // =10
               	str	x1, [x0]
               	mov	x2, #0xb                // =11
               	mov	x3, #0xc                // =12
               	stp	x1, x2, [x0, #0x8]
               	str	x3, [x0, #0x18]
               	ret

<main>:
               	str	x20, [sp, #-0x60]!
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	add	x0, sp, #0x10
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	cmp	x0, #0x130
               	b.eq	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, #0x1               // =1
               	add	x0, sp, #0x30
               	mov	x1, #0xa                // =10
               	bl	<addr>
               	ldr	x0, [sp, #0x30]
               	cmp	x0, #0xb
               	b.ne	<addr>
               	ldr	x0, [sp, #0x38]
               	cmp	x0, #0xc
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	cmp	x0, #0xd
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	cmp	x0, #0xd
               	b.eq	<addr>
               	ldp	x1, x2, [sp, #0x30]
               	ldp	x3, x4, [sp, #0x40]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, #0x1               // =1
               	add	x0, sp, #0x30
               	mov	x1, #0xa                // =10
               	bl	<addr>
               	ldr	x0, [sp, #0x30]
               	cmp	x0, #0xa
               	b.ne	<addr>
               	ldr	x0, [sp, #0x38]
               	cmp	x0, #0xa
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	cmp	x0, #0xb
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	cmp	x0, #0xc
               	b.eq	<addr>
               	ldp	x1, x2, [sp, #0x30]
               	ldp	x3, x4, [sp, #0x40]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, #0x1               // =1
               	mov	x0, x20
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x20, [sp], #0x60
               	ret
               	mov	x20, #0x0               // =0
               	b	<addr>
