
builtin_library_functions_need_no_declaration.x64:	file format elf64-x86-64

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

<format>:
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

<main>:
               	subq	$0x98, %rsp
               	subq	$0x20, %rsp
               	movl	$0xfffffff9, 0x78(%rsp) # imm = 0xFFFFFFF9
               	movq	$-0x8, 0x80(%rsp)
               	movq	$-0x9, 0x88(%rsp)
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x90(%rsp)
               	movl	$0xbfc00000, 0x98(%rsp) # imm = 0xBFC00000
               	movabsq	$-0x3000000000000000, %rdx # imm = 0xD000000000000000
               	movslq	0x78(%rsp), %rax
               	movq	%rax, %rcx
               	sarq	$0x1f, %rcx
               	xorl	%ecx, %eax
               	subl	%ecx, %eax
               	cmpl	$0x7, %eax
               	jne	<addr>
               	movq	0x80(%rsp), %rax
               	movq	%rax, %rcx
               	sarq	$0x3f, %rcx
               	xorq	%rcx, %rax
               	subq	%rcx, %rax
               	cmpq	$0x8, %rax
               	jne	<addr>
               	movq	0x88(%rsp), %rax
               	movq	%rax, %rcx
               	sarq	$0x3f, %rcx
               	xorq	%rcx, %rax
               	subq	%rcx, %rax
               	cmpq	$0x9, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
               	movq	0x88(%rsp), %rax
               	movq	%rax, %rcx
               	sarq	$0x3f, %rcx
               	xorq	%rcx, %rax
               	subq	%rcx, %rax
               	cmpq	$0x9, %rax
               	jne	<addr>
               	movl	0x78(%rsp), %eax
               	negl	%eax
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	sarq	$0x1f, %rcx
               	xorl	%ecx, %eax
               	subl	%ecx, %eax
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
               	movsd	0x90(%rsp), %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movss	0x98(%rsp), %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leaq	0x20(%rsp), %r9
               	movq	%rdx, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	leaq	0x30(%rsp), %rax
               	movabsq	$-0x3000000000000000, %rcx # imm = 0xD000000000000000
               	movq	%rcx, 0x30(%rsp)
               	movq	$0x4000, 0x38(%rsp)     # imm = 0x4000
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
               	addq	$0x98, %rsp
               	retq
               	movsd	0x90(%rsp), %xmm0
               	movsd	0x90(%rsp), %xmm1
               	mulsd	%xmm1, %xmm0
               	sqrtsd	%xmm0, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x90(%rsp), %xmm0
               	roundsd	$0x9, %xmm0, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movss	0x98(%rsp), %xmm0
               	roundss	$0xa, %xmm0, %xmm0
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
               	movq	$0x6, 0xa0(%rsp)
               	movl	$0x3, 0xa8(%rsp)
               	movq	0xa0(%rsp), %rdx
               	leaq	0x58(%rsp), %rdi
               	movl	$0x78, %esi
               	callq	<addr>
               	movq	0xa0(%rsp), %rdx
               	leaq	0x58(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	leaq	0x58(%rsp), %rdi
               	callq	<addr>
               	cmpq	$0x5, %rax
               	jne	<addr>
               	leaq	0x58(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
               	movl	0xa8(%rsp), %edx
               	leaq	0x58(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x58(%rsp), %rdi
               	movl	$0x6c, %esi
               	callq	<addr>
               	leaq	0x58(%rsp), %rcx
               	addq	$0x2, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
               	movl	0xa8(%rsp), %edx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	0xa8(%rsp), %edx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x8, %eax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	leaq	0x58(%rsp), %rdi
               	movl	$0x20, %esi
               	leaq	<rip>, %rdx
               	movl	$0x2a, %ecx
               	leaq	<rip>, %r8
               	movb	$0x1, %al
               	callq	<addr>
               	cmpl	$0x9, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
               	leaq	0x58(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
               	movq	0xa0(%rsp), %rdi
               	callq	<addr>
               	movq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movl	$0xb, %eax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
               	movq	0xa0(%rsp), %rdx
               	movq	%rcx, 0x40(%rsp)
               	movq	%rcx, %rdi
               	leaq	0x58(%rsp), %rsi
               	callq	<addr>
               	movq	0x40(%rsp), %rcx
               	movq	0xa0(%rsp), %rdx
               	movq	%rcx, 0x40(%rsp)
               	movq	%rcx, %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rax, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	0x40(%rsp), %rcx
               	movq	%rcx, %rdi
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	$0xc, %ecx
               	movq	0x48(%rsp), %r10
               	testq	%r10, %r10
               	cmovneq	%rcx, %rax
               	addq	$0x20, %rsp
               	addq	$0x98, %rsp
               	retq
