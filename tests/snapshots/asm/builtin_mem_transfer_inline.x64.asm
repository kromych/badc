
builtin_mem_transfer_inline.x64:	file format elf64-x86-64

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
               	subq	$0x418, %rsp            # imm = 0x418
               	leaq	<rip>, %rcx # <addr>
               	movl	$0x11223344, <rip> # imm = 0x11223344
                                                # <addr>
               	movl	$0x11223345, <rip> # imm = 0x11223345
                                                # <addr>
               	movl	$0x11223346, <rip> # imm = 0x11223346
                                                # <addr>
               	movl	$0x11223347, <rip> # imm = 0x11223347
                                                # <addr>
               	movl	$0x11223348, <rip> # imm = 0x11223348
                                                # <addr>
               	movabsq	$0x5a5a5a5a5a5a5a5a, %rax # imm = 0x5A5A5A5A5A5A5A5A
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	xorl	%eax, %eax
               	movb	%al, (%rcx,%rax)
               	leal	0x1(%rax), %edx
               	movb	%dl, 0x1(%rcx,%rax)
               	leal	0x2(%rax), %edx
               	movb	%dl, 0x2(%rcx,%rax)
               	leal	0x3(%rax), %edx
               	movb	%dl, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x18, %eax
               	jl	<addr>
               	leaq	<rip>, %rax # <addr>
               	movups	(%rax), %xmm0
               	movups	%xmm0, 0x4(%rax)
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x418, %rsp            # imm = 0x418
               	retq
               	cmpb	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x6, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x8, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xa, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xb, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xc, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xd, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xe, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xf, <rip> # <addr>
               	jne	<addr>
               	xorl	%ecx, %ecx
               	movb	%cl, (%rax,%rcx)
               	leal	0x1(%rcx), %edx
               	movb	%dl, 0x1(%rax,%rcx)
               	leal	0x2(%rcx), %edx
               	movb	%dl, 0x2(%rax,%rcx)
               	leal	0x3(%rcx), %edx
               	movb	%dl, 0x3(%rax,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	leaq	<rip>, %rax # <addr>
               	movups	0x4(%rax), %xmm0
               	movups	%xmm0, (%rax)
               	cmpb	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x418, %rsp            # imm = 0x418
               	retq
               	cmpb	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x6, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x8, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xa, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xb, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xc, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xd, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xe, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xf, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x10, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x11, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x12, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x13, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	leal	(%rax,%rax,2), %edx
               	movb	%dl, 0x10(%rsp,%rax)
               	leal	0x1(%rax), %edx
               	leal	(%rdx,%rdx,2), %edx
               	movb	%dl, 0x11(%rsp,%rax)
               	leal	0x2(%rax), %edx
               	leal	(%rdx,%rdx,2), %edx
               	movb	%dl, 0x12(%rsp,%rax)
               	leal	0x3(%rax), %edx
               	leal	(%rdx,%rdx,2), %edx
               	movb	%dl, 0x13(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	leaq	0x210(%rsp), %rdx
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x200, %edx            # imm = 0x200
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	xorl	%eax, %eax
               	movzbq	0x210(%rsp,%rax), %rsi
               	leal	(%rax,%rax,2), %ecx
               	andl	$0xff, %ecx
               	cmpl	%ecx, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	leaq	0x210(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movq	$0x0, 0x10(%rcx)
               	xorl	%eax, %eax
               	cmpb	$0x0, 0x210(%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x18, %eax
               	jb	<addr>
               	cmpb	$0x48, 0x228(%rsp)
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x418, %rsp            # imm = 0x418
               	retq
               	xorl	%eax, %eax
               	addq	$0x418, %rsp            # imm = 0x418
               	retq
               	movl	$0x8, %eax
               	addq	$0x418, %rsp            # imm = 0x418
               	retq
               	movl	$0x7, %eax
               	addq	$0x418, %rsp            # imm = 0x418
               	retq
