
computed_goto_dispatch_phis.x64:	file format elf64-x86-64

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

<run>:
               	pushq	%rbx
               	xorl	%r8d, %r8d
               	movl	$0x1, %ecx
               	movq	<rip>, %rax # <addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	leaq	<rip>, %rbx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	<rip>, %r9 # <addr>
               	movq	%rcx, %rax
               	jmpq	*%r9
               	addq	$0x8, %rsi
               	leaq	0x1(%rax), %r9
               	movq	(%rdi,%rax,8), %r10
               	movq	%r10, -0x8(%rsi)
               	leaq	0x1(%r9), %r10
               	movq	0x8(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	jmpq	*%r9
               	addq	$-0x8, %rsi
               	movq	-0x8(%rsi), %r9
               	movq	(%rsi), %r10
               	addq	%r10, %r9
               	movq	%r9, -0x8(%rsi)
               	leaq	0x1(%rax), %r10
               	movq	(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	jmpq	*%r9
               	addq	$-0x8, %rsi
               	movq	-0x8(%rsi), %r9
               	movq	(%rsi), %r10
               	subq	%r10, %r9
               	movq	%r9, -0x8(%rsi)
               	leaq	0x1(%rax), %r10
               	movq	(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	jmpq	*%r9
               	addq	$-0x8, %rsi
               	movq	-0x8(%rsi), %r9
               	movq	(%rsi), %r10
               	imulq	%r10, %r9
               	movq	%r9, -0x8(%rsi)
               	leaq	0x1(%rax), %r10
               	movq	(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	jmpq	*%r9
               	movq	-0x8(%rsi), %r9
               	movq	%r9, (%rsi)
               	addq	$0x8, %rsi
               	leaq	0x1(%rax), %r10
               	movq	(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	jmpq	*%r9
               	movq	-0x8(%rsi), %r9
               	movq	-0x10(%rsi), %r10
               	movq	%r10, -0x8(%rsi)
               	movq	%r9, -0x10(%rsi)
               	leaq	0x1(%rax), %r10
               	movq	(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	jmpq	*%r9
               	leaq	0x1(%rax), %r9
               	movq	(%rdi,%rax,8), %rax
               	cmpq	$0x0, -0x8(%rsi)
               	cmovneq	%rax, %r9
               	leaq	0x1(%r9), %rax
               	movq	(%rdi,%r9,8), %r9
               	movq	(%rdx,%r9,8), %r10
               	incq	%r10
               	movq	%r10, (%rdx,%r9,8)
               	incq	%rcx
               	movq	(%rbx,%r9,8), %r9
               	jmpq	*%r9
               	addq	$-0x1, -0x8(%rsi)
               	leaq	0x1(%rax), %r10
               	movq	(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	jmpq	*%r9
               	addq	$0x2, %r8
               	incq	%r8
               	leaq	0x1(%rax), %r10
               	movq	(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	jmpq	*%r9
               	movq	(%rdi,%rax,8), %r9
               	addq	%r8, %r9
               	movq	0x8(%rdi,%rax,8), %r8
               	shlq	%r8
               	addq	%r9, %r8
               	movq	0x10(%rdi,%rax,8), %r9
               	leaq	(%r9,%r9,2), %r9
               	addq	%r8, %r9
               	movq	0x18(%rdi,%rax,8), %r8
               	shlq	$0x2, %r8
               	addq	%r9, %r8
               	leaq	0x4(%rax), %r9
               	leaq	0x1(%r9), %r10
               	movq	0x20(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	nop
               	jmpq	*%r9
               	leaq	0x1(%rax), %r10
               	movq	(%rdi,%rax,8), %rax
               	movq	(%rdx,%rax,8), %r9
               	incq	%r9
               	movq	%r9, (%rdx,%rax,8)
               	incq	%rcx
               	movq	(%rbx,%rax,8), %r9
               	movq	%r10, %rax
               	jmpq	*%r9
               	jmp	<addr>
               	movq	-0x8(%rsi), %rax
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	imulq	$0xa, %r8, %rdx
               	addq	%rdx, %rax
               	addq	%rcx, %rax
               	popq	%rbx
               	retq

<run_switch>:
               	xorl	%r8d, %r8d
               	movq	%r8, %rax
               	movq	%r8, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jae	<addr>
               	leaq	<rip>, %r11 # <addr>
               	movq	(%r11,%r9,8), %r10
               	jmpq	*%r10
               	addq	$0x8, %rsi
               	incq	%rcx
               	movq	0x8(%rdi,%rdx,8), %rdx
               	movq	%rdx, -0x8(%rsi)
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	jmp	<addr>
               	addq	$-0x8, %rsi
               	movq	-0x8(%rsi), %rdx
               	movq	(%rsi), %r9
               	addq	%r9, %rdx
               	movq	%rdx, -0x8(%rsi)
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	addq	$-0x8, %rsi
               	movq	-0x8(%rsi), %rdx
               	movq	(%rsi), %r9
               	subq	%r9, %rdx
               	movq	%rdx, -0x8(%rsi)
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	jmp	<addr>
               	addq	$-0x8, %rsi
               	movq	-0x8(%rsi), %rdx
               	movq	(%rsi), %r9
               	imulq	%r9, %rdx
               	movq	%rdx, -0x8(%rsi)
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	nop
               	jmp	<addr>
               	movq	-0x8(%rsi), %rdx
               	movq	%rdx, (%rsi)
               	addq	$0x8, %rsi
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	nop
               	cmpq	$0xd, %r9
               	jb	<addr>
               	jmp	<addr>
               	movq	-0x8(%rsi), %rdx
               	movq	-0x10(%rsi), %r9
               	movq	%r9, -0x8(%rsi)
               	movq	%rdx, -0x10(%rsi)
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	jmp	<addr>
               	incq	%rcx
               	movq	0x8(%rdi,%rdx,8), %rdx
               	cmpq	$0x0, -0x8(%rsi)
               	cmoveq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	nopl	(%rax,%rax)
               	cmpq	$0xd, %r9
               	jb	<addr>
               	jmp	<addr>
               	addq	$-0x1, -0x8(%rsi)
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	jmp	<addr>
               	addq	$0x3, %rax
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	jmp	<addr>
               	incq	%rax
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	jmp	<addr>
               	movq	0x8(%rdi,%rdx,8), %rdx
               	addq	%rax, %rdx
               	movq	0x8(%rdi,%rcx,8), %rax
               	shlq	%rax
               	addq	%rdx, %rax
               	movq	0x10(%rdi,%rcx,8), %rdx
               	leaq	(%rdx,%rdx,2), %rdx
               	addq	%rax, %rdx
               	movq	0x18(%rdi,%rcx,8), %rax
               	shlq	$0x2, %rax
               	addq	%rdx, %rax
               	leaq	0x4(%rcx), %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	jmp	<addr>
               	movq	%rcx, %rdx
               	leaq	0x1(%rdx), %rcx
               	movq	(%rdi,%rdx,8), %r9
               	incq	%r8
               	cmpq	$0xd, %r9
               	jb	<addr>
               	movq	-0x8(%rsi), %rcx
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	imulq	$0xa, %rax, %rax
               	addq	%rcx, %rax
               	addq	%r8, %rax
               	retq

<records>:
               	pushq	%rbx
               	movq	%rsi, %rbx
               	xorl	%ecx, %ecx
               	leaq	0x1(%rdi), %rax
               	movq	<rip>, %r9 # <addr>
               	movq	%rcx, %r8
               	movq	%rcx, %rdx
               	movq	%rcx, %rdi
               	jmpq	*%r9
               	incq	%rdi
               	movzbq	(%rax), %r9
               	testl	%r9d, %r9d
               	jne	<addr>
               	incq	%rax
               	addq	$0x64, %rdx
               	incq	%rax
               	movzbq	-0x1(%rax), %r9
               	shlq	$0x4, %r9
               	addq	%rbx, %r9
               	movq	(%r9), %r10
               	movq	0x8(%r9), %r9
               	cmpq	%r8, %r9
               	cmovgq	%r10, %rcx
               	cmovgq	%r9, %r8
               	incq	%rdx
               	leaq	<rip>, %rsi # <addr>
               	incq	%rax
               	movzbq	-0x1(%rax), %r9
               	movq	(%rsi,%r9,8), %r9
               	jmpq	*%r9
               	leaq	<rip>, %rsi # <addr>
               	incq	%rax
               	movq	(%rsi,%r9,8), %r9
               	jmpq	*%r9
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	imulq	$0x2710, %rcx, %rax     # imm = 0x2710
               	imulq	$0x3e8, %r8, %rcx       # imm = 0x3E8
               	addq	%rcx, %rax
               	imulq	$0xa, %rdx, %rcx
               	addq	%rcx, %rax
               	addq	%rdi, %rax
               	popq	%rbx
               	retq

<depth>:
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	movzbq	(%rdi), %rdx
               	movq	(%rcx,%rdx,8), %rdx
               	jmpq	*%rdx
               	movzbq	0x1(%rdi), %rdx
               	addq	$0x2, %rdi
               	addq	%rdx, %rax
               	nop
               	jmp	<addr>
               	retq

<main>:
               	subq	$0x98, %rsp
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x10(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rcx, 0x8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x10(%rsp), %rsi
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	$0x1badb, %rcx          # imm = 0x1BADB
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	addq	%rax, %rcx
               	movq	<rip>, %rdx # <addr>
               	addq	%rdx, %rcx
               	movq	<rip>, %rdx # <addr>
               	addq	%rcx, %rdx
               	movq	<rip>, %rcx # <addr>
               	addq	%rcx, %rdx
               	cmpq	$0x1f, %rdx
               	jne	<addr>
               	movq	<rip>, %rdx # <addr>
               	cmpq	$0x3, %rdx
               	jne	<addr>
               	cmpq	$0x1, %rax
               	jne	<addr>
               	cmpq	$0x1, %rcx
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x98, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x15403, %rax          # imm = 0x15403
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x98, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpq	$0xf, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x98, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x98, %rsp
               	retq
