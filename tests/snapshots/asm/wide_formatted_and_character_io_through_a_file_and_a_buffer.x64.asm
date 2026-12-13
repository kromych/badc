
wide_formatted_and_character_io_through_a_file_and_a_buffer.x64:	file format elf64-x86-64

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

<vformat>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xc0(%rbp), %rcx
               	movl	$0x18, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0xd0(%rbp), %rdi
               	movq	-0xc8(%rbp), %rsi
               	movq	-0xc0(%rbp), %rdx
               	leaq	-0x18(%rbp), %rcx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<vscan>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xc8(%rbp), %rcx
               	movl	$0x10, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0xd0(%rbp), %rdi
               	movq	-0xc8(%rbp), %rsi
               	leaq	-0x18(%rbp), %rdx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<vfile_print>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xc8(%rbp), %rcx
               	movl	$0x10, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0xd0(%rbp), %rdi
               	movq	-0xc8(%rbp), %rsi
               	leaq	-0x18(%rbp), %rdx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<vfile_scan>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xc8(%rbp), %rcx
               	movl	$0x10, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0xd0(%rbp), %rdi
               	movq	-0xc8(%rbp), %rsi
               	leaq	-0x18(%rbp), %rdx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<file>:
               	subq	$0x80, %rsp
               	pushq	%rbx
               	callq	<addr>
               	movq	%rax, %rbx
               	xorl	%esi, %esi
               	movl	%esi, 0x10(%rsp)
               	movl	%esi, 0x18(%rsp)
               	testq	%rbx, %rbx
               	jne	<addr>
               	movl	$0xa, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jg	<addr>
               	movl	$0xb, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x7, %edx
               	leaq	<rip>, %rcx # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x8, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rsi
               	movl	$0x78, %edi
               	callq	<addr>
               	cmpl	$0x78, %eax
               	jne	<addr>
               	movq	%rbx, %rsi
               	movl	$0x79, %edi
               	callq	<addr>
               	cmpl	$0x79, %eax
               	jne	<addr>
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movl	$0xd, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	0x10(%rsp), %rdx
               	leaq	0x20(%rsp), %rcx
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x2, %rax
               	jne	<addr>
               	cmpl	$0x7, 0x10(%rsp)
               	jne	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	cmpl	$0xa, %eax
               	jne	<addr>
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	0x18(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x8, 0x18(%rsp)
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	cmpl	$0x78, %eax
               	jne	<addr>
               	movq	%rbx, %rsi
               	movl	$0x78, %edi
               	callq	<addr>
               	cmpl	$0x78, %eax
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdx
               	leaq	0x40(%rsp), %rdi
               	movl	$0x10, %esi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movl	%eax, %eax
               	movl	$0xffffffff, %r11d      # imm = 0xFFFFFFFF
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x11, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq

<strings_and_conversions>:
               	subq	$0x78, %rsp
               	subq	$0x20, %rsp
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %rax # <addr>
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%rdi)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%rdi)
               	movq	$0x0, 0x40(%rsp)
               	leaq	0x48(%rsp), %rax
               	movq	$0x0, (%rax)
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x2, %edx
               	callq	<addr>
               	leaq	0x50(%rsp), %rdi
               	cmpq	%rdi, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x14, %eax
               	addq	$0x20, %rsp
               	addq	$0x78, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x3, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x3, %rax
               	je	<addr>
               	movl	$0x15, %eax
               	addq	$0x20, %rsp
               	addq	$0x78, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	0xc(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x2c(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x16, %eax
               	addq	$0x20, %rsp
               	addq	$0x78, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x40(%rsp), %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movabsq	$-0x218711a00, %r11     # imm = 0xFFFFFFFDE78EE600
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	0x40(%rsp), %rax
               	cmpl	$0x0, (%rax)
               	je	<addr>
               	movl	$0x17, %eax
               	addq	$0x20, %rsp
               	addq	$0x78, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	movl	$0xa, %edx
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0x18, %eax
               	addq	$0x20, %rsp
               	addq	$0x78, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x40(%rsp), %rsi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movq	0x40(%rsp), %rax
               	cmpl	$0x78, (%rax)
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	callq	<addr>
               	fstpt	0x20(%rsp)
               	leaq	0x20(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x30(%rsp)
               	movq	$0x3ffd, 0x38(%rsp)     # imm = 0x3FFD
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
               	movl	$0x19, %eax
               	addq	$0x20, %rsp
               	addq	$0x78, %rsp
               	retq
               	leaq	0x48(%rsp), %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x1, %esi
               	leaq	0x48(%rsp), %rdx
               	callq	<addr>
               	cmpq	$0x1, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x1, %esi
               	leaq	0x48(%rsp), %rdx
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1a, %eax
               	addq	$0x20, %rsp
               	addq	$0x78, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x78, %rsp
               	retq

<main>:
               	subq	$0xc8, %rsp
               	movl	$0x0, 0x8(%rsp)
               	movl	$0x0, 0x10(%rsp)
               	movq	$0x0, 0x18(%rsp)
               	leaq	0x40(%rsp), %rdi
               	movl	$0x20, %esi
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x2a, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x7a, %r9d
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x7, %rax
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0xc8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0xc8, %rsp
               	retq
               	leaq	0x40(%rsp), %rdi
               	movl	$0x4, %esi
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x3039, %ecx           # imm = 0x3039
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	leaq	0x40(%rsp), %rdi
               	movl	$0x4, %esi
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x7b, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x3, %eax
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	leaq	0x40(%rsp), %rdi
               	movl	$0x20, %esi
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rcx # <addr>
               	movq	$-0x7, %r8
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x6, %eax
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	0x8(%rsp), %rdx
               	leaq	0x20(%rsp), %rcx
               	leaq	0x18(%rsp), %r8
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	cmpl	$0x11, 0x8(%rsp)
               	jne	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movsd	0x18(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	0x8(%rsp), %rdx
               	leaq	0x10(%rsp), %rcx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	cmpl	$0x9, 0x8(%rsp)
               	jne	<addr>
               	cmpl	$-0x3, 0x10(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
