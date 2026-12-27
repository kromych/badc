
sysv_x87_unions.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<make_u2>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, (%rsp)
               	movq	$0x4000, 0x8(%rsp)      # imm = 0x4000
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x18, %rsp
               	retq

<make_u1>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rax
               	movabsq	$-0x2000000000000000, %rcx # imm = 0xE000000000000000
               	movq	%rcx, (%rsp)
               	movq	$0x4000, 0x8(%rsp)      # imm = 0x4000
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x18, %rsp
               	retq

<make_s1>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rax
               	movabsq	$-0x7000000000000000, %rcx # imm = 0x9000000000000000
               	movq	%rcx, (%rsp)
               	movq	$0x4001, 0x8(%rsp)      # imm = 0x4001
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x18, %rsp
               	retq

<take_u2>:
               	subq	$0x48, %rsp
               	subq	$0x20, %rsp
               	movq	0x70(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x78(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	leaq	0x20(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, 0x30(%rsp)
               	movq	$0x4002, 0x38(%rsp)     # imm = 0x4002
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	fstpt	0x40(%rsp)
               	movl	$0x3, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq

<take_s1>:
               	subq	$0x58, %rsp
               	subq	$0x20, %rsp
               	movq	0x80(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x88(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movl	$0x2bc, %edi            # imm = 0x2BC
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x30(%rsp)
               	leaq	0x20(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, 0x40(%rsp)
               	movq	$0x4002, 0x48(%rsp)     # imm = 0x4002
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x40(%rsp)
               	movl	$0x3, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x60(%rsp)
               	leaq	0x60(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq

<swap_m1>:
               	subq	$0x40, %rsp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	0x70(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x78(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rdi, %rbx
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x50(%rsp)
               	movq	0x50(%rsp), %rax
               	movq	0x58(%rsp), %rcx
               	movq	%rax, (%rbx)
               	movq	%rcx, 0x8(%rbx)
               	movq	%rbx, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x40, %rsp
               	retq

<after_u2>:
               	movq	%rdi, %rax
               	retq

<after_s1>:
               	movq	%rdi, %rax
               	retq

<ret_u2>:
               	movabsq	$0x4004000000000000, %rax # imm = 0x4004000000000000
               	movq	%rax, -0x8(%rsp)
               	fldl	-0x8(%rsp)
               	retq

<via_u2>:
               	movq	%rdi, %rax
               	subq	$0x18, %rsp
               	movq	%rsp, %rdi
               	callq	*%rax
               	addq	$0x18, %rsp
               	retq

<via_s1>:
               	movq	%rdi, %rax
               	subq	$0x18, %rsp
               	movq	%rsp, %rdi
               	callq	*%rax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x58, %rsp
               	subq	$0x20, %rsp
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0x3fff, 0x28(%rsp)     # imm = 0x3FFF
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	movq	%rax, 0x30(%rsp)
               	movq	$0x4000, 0x38(%rsp)     # imm = 0x4000
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x40(%rsp)
               	movq	$0x3ffe, 0x48(%rsp)     # imm = 0x3FFE
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	$0x2a, %edi
               	callq	<addr>
               	cmpq	$0x2a, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x30(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	$0x2a, %edi
               	callq	<addr>
               	cmpq	$0x2a, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	callq	<addr>
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x4000, 0x68(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	-<rip>, %rdi # <addr>
               	callq	<addr>
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x4000, 0x68(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	-<rip>, %rdi # <addr>
               	callq	<addr>
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movabsq	$-0x7000000000000000, %rcx # imm = 0x9000000000000000
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x4001, 0x68(%rsp)     # imm = 0x4001
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	callq	<addr>
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movabsq	$-0x2000000000000000, %rcx # imm = 0xE000000000000000
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x4000, 0x68(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x20(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	$0x3, %edi
               	callq	<addr>
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movabsq	$-0x7000000000000000, %rcx # imm = 0x9000000000000000
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x4003, 0x68(%rsp)     # imm = 0x4003
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x30(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	$0x7, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movabsq	$-0x4a00000000000000, %rcx # imm = 0xB600000000000000
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x4008, 0x68(%rsp)     # imm = 0x4008
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x40(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	leaq	0x50(%rsp), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0x50(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x4000, 0x68(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
