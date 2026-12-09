
fcntl_lock_via_cast_fnptr.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0xa0]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x90]
               	add	x29, sp, #0x90
               	bl	<addr>
               	mov	x3, x0
               	add	x0, sp, #0x50
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	add	x0, sp, #0x50
               	mov	x1, #0x42               // =66
               	mov	x2, #0x1a4              // =420
               	bl	<addr>
               	mov	x20, x0
               	cmp	w20, #0x0
               	b.ge	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	str	xzr, [sp, #0x38]
               	str	xzr, [sp, #0x40]
               	str	xzr, [sp, #0x48]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x30]
               	mov	x0, x20
               	mov	x1, #0x6                // =6
               	add	x2, sp, #0x30
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, #0x2                // =2
               	strh	w0, [sp, #0x30]
               	mov	x0, x20
               	mov	x1, #0x6                // =6
               	add	x2, sp, #0x30
               	bl	<addr>
               	mov	x22, x0
               	mov	x0, #0x1                // =1
               	strh	w0, [sp, #0x30]
               	adrp	x0, <page>
               	ldr	x3, [x0, #0x10]
               	mov	x0, x20
               	mov	x1, #0x6                // =6
               	add	x2, sp, #0x30
               	blr	x3
               	str	x0, [sp, #0x28]
               	mov	x0, x20
               	bl	<addr>
               	add	x0, sp, #0x50
               	bl	<addr>
               	cbnz	w21, <addr>
               	cbz	w22, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	ldr	x16, [sp, #0x28]
               	cmp	w16, #0x0
               	mov	x16, #0x1               // =1
               	csel	x0, x16, xzr, ne
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
