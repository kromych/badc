
volatile_struct_assign.x64:	file format elf64-x86-64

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

<main>:
               	subq	$0x18, %rsp
               	movabsq	$0x400000003, %rax      # imm = 0x400000003
               	movq	%rax, (%rsp)
               	movl	(%rsp), %eax
               	movl	%eax, <rip> # <addr>
               	movl	0x4(%rsp), %ecx
               	movl	%ecx, <rip> # <addr>
               	cmpl	$0x3, %eax
               	jne	<addr>
               	movq	%rcx, %rax
               	cmpl	$0x4, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movabsq	$0x600000005, %rax      # imm = 0x600000005
               	movq	%rax, <rip> # <addr>
               	movl	$0x5, <rip> # <addr>
               	movl	$0x6, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x5, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	movl	0x8(%rsp), %eax
               	movl	0xc(%rsp), %ecx
               	cmpl	$0x7, %eax
               	jne	<addr>
               	cmpl	$0x8, %ecx
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0x7, %rax, %rdx
               	incq	%rdx
               	andq	$0xff, %rdx
               	movb	%dl, (%rcx,%rax)
               	leaq	0x1(%rax), %rdx
               	imulq	$0x7, %rdx, %rdx
               	incq	%rdx
               	andq	$0xff, %rdx
               	movb	%dl, 0x1(%rcx,%rax)
               	leaq	0x2(%rax), %rdx
               	imulq	$0x7, %rdx, %rdx
               	incq	%rdx
               	andq	$0xff, %rdx
               	movb	%dl, 0x2(%rcx,%rax)
               	leaq	0x3(%rax), %rdx
               	imulq	$0x7, %rdx, %rdx
               	incq	%rdx
               	andq	$0xff, %rdx
               	movb	%dl, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x400, %eax            # imm = 0x400
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0xf4243, %rax, %rdx    # imm = 0xF4243
               	subq	$0x5, %rdx
               	movq	%rdx, (%rcx,%rax,8)
               	leaq	0x1(%rax), %rdx
               	imulq	$0xf4243, %rdx, %rdx    # imm = 0xF4243
               	subq	$0x5, %rdx
               	movq	%rdx, 0x8(%rcx,%rax,8)
               	leaq	0x2(%rax), %rdx
               	imulq	$0xf4243, %rdx, %rdx    # imm = 0xF4243
               	subq	$0x5, %rdx
               	movq	%rdx, 0x10(%rcx,%rax,8)
               	leaq	0x3(%rax), %rdx
               	imulq	$0xf4243, %rdx, %rdx    # imm = 0xF4243
               	subq	$0x5, %rdx
               	movq	%rdx, 0x18(%rcx,%rax,8)
               	addq	$0x4, %rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rdi
               	movzbq	(%rdi), %rdi
               	leaq	(%rsi,%rax), %r8
               	movb	%dil, (%r8)
               	incq	%rax
               	nop
               	cmpl	$0x400, %eax            # imm = 0x400
               	jb	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rsi
               	movzbq	(%rsi), %rsi
               	leaq	(%rcx,%rax), %rdi
               	movb	%sil, (%rdi)
               	incq	%rax
               	cmpl	$0x400, %eax            # imm = 0x400
               	jb	<addr>
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	movq	(%r8), %r8
               	leaq	(%rdi,%rax), %r9
               	movq	%r8, (%r9)
               	addq	$0x8, %rax
               	cmpl	$0x800, %eax            # imm = 0x800
               	jb	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rdi
               	movq	(%rdi), %rdi
               	leaq	(%rsi,%rax), %r8
               	movq	%rdi, (%r8)
               	addq	$0x8, %rax
               	cmpl	$0x800, %eax            # imm = 0x800
               	jb	<addr>
               	xorl	%eax, %eax
               	movzbq	(%rcx,%rax), %rsi
               	imulq	$0x7, %rax, %rdx
               	incq	%rdx
               	andq	$0xff, %rdx
               	cmpl	%edx, %esi
               	jne	<addr>
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x400, %eax            # imm = 0x400
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx,%rax,8), %rdx
               	imulq	$0xf4243, %rax, %rsi    # imm = 0xF4243
               	subq	$0x5, %rsi
               	nop
               	cmpq	%rsi, %rdx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
