
sys_queue_and_timeval_macros.x64:	file format elf64-x86-64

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

<lists>:
               	subq	$0x108, %rsp            # imm = 0x108
               	leaq	0x28(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%rcx)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%rcx)
               	movups	0x40(%rax), %xmm14
               	movups	%xmm14, 0x40(%rcx)
               	movups	0x50(%rax), %xmm14
               	movups	%xmm14, 0x50(%rcx)
               	movups	0x60(%rax), %xmm14
               	movups	%xmm14, 0x60(%rcx)
               	movups	0x70(%rax), %xmm14
               	movups	%xmm14, 0x70(%rcx)
               	movups	0x80(%rax), %xmm14
               	movups	%xmm14, 0x80(%rcx)
               	movups	0x90(%rax), %xmm14
               	movups	%xmm14, 0x90(%rcx)
               	movups	0xa0(%rax), %xmm14
               	movups	%xmm14, 0xa0(%rcx)
               	movups	0xb0(%rax), %xmm14
               	movups	%xmm14, 0xb0(%rcx)
               	movups	0xc0(%rax), %xmm14
               	movups	%xmm14, 0xc0(%rcx)
               	movq	0xd0(%rax), %r10
               	movq	%r10, 0xd0(%rcx)
               	xorl	%eax, %eax
               	movq	%rax, (%rsp)
               	leaq	0x8(%rsp), %rdx
               	movq	%rax, 0x8(%rsp)
               	movq	%rdx, 0x10(%rsp)
               	leaq	0x18(%rsp), %rdx
               	movq	%rdx, 0x18(%rsp)
               	movq	%rdx, 0x20(%rsp)
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	movq	%rax, 0x30(%rsp)
               	leaq	(%rsp), %rsi
               	movq	%rax, 0x38(%rsp)
               	movq	%rcx, (%rsp)
               	movq	%rsi, 0x40(%rsp)
               	movq	%rax, 0x48(%rsp)
               	movq	<rip>, %rsi # <addr>
               	movq	%rcx, (%rsi)
               	leaq	0x20(%rcx), %rsi
               	movq	%rsi, <rip> # <addr>
               	movq	%rax, 0x50(%rsp)
               	movq	0x10(%rsp), %rsi
               	movq	%rsi, 0x58(%rsp)
               	movq	%rcx, (%rsi)
               	leaq	0x28(%rcx), %rsi
               	movq	%rsi, 0x10(%rsp)
               	movq	%rdx, 0x60(%rsp)
               	movq	0x20(%rsp), %rdx
               	movq	%rdx, 0x68(%rsp)
               	movq	0x18(%rsp), %rsi
               	leaq	0x18(%rsp), %rdi
               	cmpq	%rdi, %rsi
               	jne	<addr>
               	leaq	0x28(%rsp), %rdx
               	movq	%rdx, 0x18(%rsp)
               	movq	%rcx, 0x20(%rsp)
               	movq	%rcx, 0x78(%rsp)
               	leaq	0x48(%rcx), %rdx
               	leaq	(%rsp), %rdi
               	movq	(%rsp), %rsi
               	movq	%rsi, 0x80(%rsp)
               	testq	%rsi, %rsi
               	je	<addr>
               	leaq	0x10(%rdx), %r8
               	movq	%r8, 0x18(%rsi)
               	movq	%rdx, (%rsp)
               	movq	%rdi, 0x88(%rsp)
               	movq	%rax, 0x90(%rsp)
               	movq	<rip>, %rsi # <addr>
               	movq	%rdx, (%rsi)
               	leaq	0x20(%rdx), %rsi
               	movq	%rsi, <rip> # <addr>
               	movq	%rax, 0x98(%rsp)
               	movq	0x10(%rsp), %rsi
               	movq	%rsi, 0xa0(%rsp)
               	movq	%rdx, (%rsi)
               	leaq	0x28(%rdx), %rsi
               	movq	%rsi, 0x10(%rsp)
               	leaq	0x18(%rsp), %rsi
               	movq	%rsi, 0xa8(%rsp)
               	movq	0x20(%rsp), %rsi
               	movq	%rsi, 0xb0(%rsp)
               	movq	0x18(%rsp), %rdi
               	leaq	0x18(%rsp), %r8
               	cmpq	%r8, %rdi
               	jne	<addr>
               	movq	%rdx, 0x18(%rsp)
               	leaq	0x18(%rsp), %rsi
               	movq	%rdx, 0x20(%rsp)
               	movq	%rdx, 0xc0(%rsp)
               	leaq	0x90(%rcx), %rdx
               	leaq	(%rsp), %rdi
               	movq	(%rsp), %rcx
               	movq	%rcx, 0xc8(%rsp)
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	0x10(%rdx), %r8
               	movq	%r8, 0x18(%rcx)
               	movq	%rdx, (%rsp)
               	movq	%rdi, 0xd0(%rsp)
               	movq	%rax, 0xd8(%rsp)
               	movq	<rip>, %rcx # <addr>
               	movq	%rdx, (%rcx)
               	leaq	0x20(%rdx), %rcx
               	movq	%rcx, <rip> # <addr>
               	movq	%rax, 0xe0(%rsp)
               	movq	0x10(%rsp), %rcx
               	movq	%rcx, 0xe8(%rsp)
               	movq	%rdx, (%rcx)
               	leaq	0x28(%rdx), %rcx
               	movq	%rcx, 0x10(%rsp)
               	movq	%rsi, 0xf0(%rsp)
               	movq	0x20(%rsp), %rcx
               	movq	%rcx, 0xf8(%rsp)
               	movq	0x18(%rsp), %rsi
               	leaq	0x18(%rsp), %rdi
               	cmpq	%rdi, %rsi
               	jne	<addr>
               	movq	%rdx, 0x18(%rsp)
               	movq	%rdx, 0x20(%rsp)
               	movq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	imulq	$0xa, %rax, %rax
               	movslq	(%rcx), %rsi
               	addq	%rsi, %rax
               	movq	0x8(%rcx), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	cmpq	$0x141, %rax            # imm = 0x141
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	xorl	%ecx, %ecx
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	je	<addr>
               	imulq	$0xa, %rcx, %rcx
               	movslq	(%rax), %rsi
               	addq	%rsi, %rcx
               	movq	0x10(%rax), %rax
               	testq	%rax, %rax
               	jne	<addr>
               	cmpq	$0x141, %rcx            # imm = 0x141
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	imulq	$0xa, %rcx, %rcx
               	movslq	(%rax), %rsi
               	addq	%rsi, %rcx
               	movq	0x20(%rax), %rax
               	testq	%rax, %rax
               	jne	<addr>
               	cmpq	$0x7b, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	xorl	%ecx, %ecx
               	movq	0x10(%rsp), %rax
               	movq	0x8(%rax), %rax
               	movq	(%rax), %rax
               	testq	%rax, %rax
               	je	<addr>
               	imulq	$0xa, %rcx, %rcx
               	movslq	(%rax), %rsi
               	addq	%rsi, %rcx
               	movq	0x30(%rax), %rax
               	movq	0x8(%rax), %rax
               	movq	(%rax), %rax
               	testq	%rax, %rax
               	jne	<addr>
               	cmpq	$0x141, %rcx            # imm = 0x141
               	jne	<addr>
               	movq	0x10(%rsp), %rax
               	movq	0x8(%rax), %rax
               	movq	(%rax), %rcx
               	leaq	0x28(%rsp), %rax
               	leaq	0x90(%rax), %rsi
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	movq	0xa0(%rsp), %rcx
               	movq	0x8(%rcx), %rcx
               	cmpq	%rax, (%rcx)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	xorl	%ecx, %ecx
               	leaq	0x18(%rsp), %rsi
               	movq	0x18(%rsp), %rax
               	cmpq	%rsi, %rax
               	je	<addr>
               	imulq	$0xa, %rcx, %rcx
               	movslq	(%rax), %rdi
               	addq	%rdi, %rcx
               	movq	0x38(%rax), %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	cmpq	$0x7b, %rcx
               	jne	<addr>
               	movq	0x20(%rsp), %rcx
               	leaq	0x28(%rsp), %rax
               	leaq	0x90(%rax), %rsi
               	cmpq	%rsi, %rcx
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	leaq	0x48(%rax), %rcx
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	movq	0x8(%rdx), %rdx
               	leaq	0x28(%rsp), %rcx
               	movq	0x80(%rsp), %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	0x88(%rsp), %rsi
               	movq	%rsi, 0x18(%rax)
               	movq	0x88(%rsp), %rax
               	movq	0x80(%rsp), %rsi
               	movq	%rsi, (%rax)
               	leaq	<rip>, %rdi # <addr>
               	movq	<rip>, %rax # <addr>
               	leaq	0x48(%rcx), %rsi
               	cmpq	%rsi, %rax
               	jne	<addr>
               	movq	0x20(%rax), %rax
               	movq	%rax, <rip> # <addr>
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rdi, <rip> # <addr>
               	movq	0x98(%rsp), %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	0xa0(%rsp), %rcx
               	movq	%rcx, 0x30(%rax)
               	movq	0xa0(%rsp), %rax
               	movq	0x98(%rsp), %rcx
               	movq	%rcx, (%rax)
               	movq	0xa8(%rsp), %rax
               	leaq	0x18(%rsp), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	0xb0(%rsp), %rax
               	movq	%rax, 0x20(%rsp)
               	movq	0xb0(%rsp), %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	0xa8(%rsp), %rax
               	movq	%rax, 0x18(%rsp)
               	xorl	%eax, %eax
               	testq	%rdx, %rdx
               	je	<addr>
               	imulq	$0xa, %rax, %rax
               	movslq	(%rdx), %rcx
               	addq	%rcx, %rax
               	movq	0x8(%rdx), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	imulq	$0xa, %rax, %rax
               	movslq	(%rcx), %rdx
               	addq	%rdx, %rax
               	movq	0x10(%rcx), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	imulq	$0xa, %rax, %rax
               	movslq	(%rcx), %rdx
               	addq	%rdx, %rax
               	movq	0x20(%rcx), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	imulq	$0xa, %rax, %rax
               	movslq	(%rcx), %rdx
               	addq	%rdx, %rax
               	movq	0x28(%rcx), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	0x18(%rsp), %rdx
               	movq	0x18(%rsp), %rcx
               	cmpq	%rdx, %rcx
               	je	<addr>
               	imulq	$0xa, %rax, %rax
               	movslq	(%rcx), %rsi
               	addq	%rsi, %rax
               	movq	0x38(%rcx), %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	movl	$0xbaa145b1, %r11d      # imm = 0xBAA145B1
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	leaq	0x28(%rsp), %rax
               	movq	0xe8(%rsp), %rcx
               	movq	%rcx, 0xa0(%rsp)
               	leaq	0x90(%rax), %rdx
               	movq	%rdx, 0x98(%rsp)
               	leaq	0x48(%rax), %rdx
               	movq	%rdx, (%rcx)
               	leaq	0x70(%rax), %rcx
               	movq	%rcx, 0xe8(%rsp)
               	movq	0x38(%rsp), %rcx
               	movq	%rcx, 0x80(%rsp)
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	0x58(%rax), %rsi
               	movq	%rsi, 0x18(%rcx)
               	movq	%rdx, 0x38(%rsp)
               	addq	$0x10, %rax
               	movq	%rax, 0x88(%rsp)
               	xorl	%eax, %eax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	imulq	$0xa, %rax, %rax
               	movslq	(%rcx), %rdx
               	addq	%rdx, %rax
               	movq	0x28(%rcx), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	imulq	$0xa, %rax, %rax
               	movslq	(%rcx), %rdx
               	addq	%rdx, %rax
               	movq	0x10(%rcx), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	cmpq	$0x1e1b0, %rax          # imm = 0x1E1B0
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	0x20(%rax), %rax
               	movq	%rax, <rip> # <addr>
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rcx, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	leaq	0x28(%rsp), %rcx
               	addq	$0x90, %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x0, 0xd8(%rsp)
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	xorl	%eax, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	movq	0xa8(%rsp), %rcx
               	movq	%rcx, 0x38(%rax)
               	jmp	<addr>
               	movq	0xb0(%rsp), %rsi
               	movq	%rsi, 0x40(%rax)
               	jmp	<addr>
               	movq	0xa0(%rsp), %rax
               	movq	%rax, 0x10(%rsp)
               	jmp	<addr>
               	movq	%rcx, %rax
               	movq	0x20(%rax), %rcx
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	movq	0x20(%rcx), %rcx
               	movq	%rcx, 0x20(%rax)
               	testq	%rcx, %rcx
               	jne	<addr>
               	addq	$0x20, %rax
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movq	%rdx, %rsi
               	movq	0x8(%rsi), %rax
               	cmpq	%rcx, %rax
               	je	<addr>
               	movq	%rax, %rsi
               	movq	0x8(%rsi), %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	0x8(%rax), %rax
               	movq	%rax, 0x8(%rsi)
               	jmp	<addr>
               	movq	%rdx, 0x38(%rcx)
               	jmp	<addr>
               	movq	%rdx, 0x38(%rsi)
               	jmp	<addr>
               	movq	%rcx, 0x38(%rdx)
               	jmp	<addr>
               	movl	$0x1, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq

<main>:
               	subq	$0x38, %rsp
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	leaq	0x20(%rsp), %rsi
               	movq	%rcx, 0x8(%rsp)
               	movq	%rdx, (%rsi)
               	addq	$0x8, %rdx
               	movq	%rdx, 0x28(%rsp)
               	movq	0x20(%rsp), %rdx
               	movq	%rdx, 0x18(%rsp)
               	testq	%rdx, %rdx
               	jne	<addr>
               	leaq	0x8(%rax), %rdx
               	movq	%rdx, 0x28(%rsp)
               	movq	%rax, 0x20(%rsp)
               	testq	%rax, %rax
               	je	<addr>
               	imull	$0xa, %ecx, %ecx
               	addl	(%rax), %ecx
               	movq	0x8(%rax), %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x20(%rsp), %rdi
               	movq	0x20(%rsp), %rax
               	leaq	(%rsp), %rsi
               	cmpq	%rsi, %rax
               	jne	<addr>
               	movq	0x8(%rax), %rax
               	movq	%rax, 0x20(%rsp)
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rdi, 0x28(%rsp)
               	cmpl	$0x15, %ecx
               	jne	<addr>
               	movq	0x20(%rsp), %rax
               	leaq	0x10(%rsp), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x0, 0x18(%rsp)
               	jne	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	testl	%eax, %eax
               	cmoveq	%rcx, %rax
               	addq	$0x38, %rsp
               	retq
               	movl	$0xe, %eax
               	jmp	<addr>
               	movq	%rdx, %rax
               	movq	0x8(%rax), %rdx
               	cmpq	%rsi, %rdx
               	jne	<addr>
               	movq	0x8(%rdx), %rdx
               	movq	%rdx, 0x8(%rax)
               	testq	%rdx, %rdx
               	jne	<addr>
               	addq	$0x8, %rax
               	movq	%rax, 0x28(%rsp)
               	jmp	<addr>
