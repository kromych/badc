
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
               	subq	$0x428, %rsp            # imm = 0x428
               	movabsq	$0x123456789abcdef, %rax # imm = 0x123456789ABCDEF
               	movabsq	$-0x123456789abcdf0, %rcx # imm = 0xFEDCBA9876543210
               	movq	%rax, 0x8(%rsp)
               	movq	%rcx, 0x10(%rsp)
               	movabsq	$0x5adeadbeef, %rax     # imm = 0x5ADEADBEEF
               	movq	%rax, 0x18(%rsp)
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
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x11223344, %eax       # imm = 0x11223344
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x11223345, %eax       # imm = 0x11223345
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x11223346, %eax       # imm = 0x11223346
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x11223347, %eax       # imm = 0x11223347
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x11223348, %eax       # imm = 0x11223348
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movzbq	0x1c(%rsp), %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastb	%xmm0, %xmm0
               	movups	%xmm0, (%rcx)
               	cmpl	$0x5a, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5a, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rax)
               	leal	0x1(%rax), %esi
               	movb	%sil, 0x1(%rcx,%rax)
               	leal	0x2(%rax), %esi
               	movb	%sil, 0x2(%rcx,%rax)
               	leal	0x3(%rax), %esi
               	movb	%sil, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x18, %eax
               	jl	<addr>
               	leaq	<rip>, %rax # <addr>
               	movups	(%rax), %xmm0
               	movups	%xmm0, 0x4(%rax)
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x428, %rsp            # imm = 0x428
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
               	leaq	<rip>, %rdx # <addr>
               	cmpb	$0xd, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xe, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xf, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rax)
               	leal	0x1(%rax), %esi
               	movb	%sil, 0x1(%rcx,%rax)
               	leal	0x2(%rax), %esi
               	movb	%sil, 0x2(%rcx,%rax)
               	leal	0x3(%rax), %esi
               	movb	%sil, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x18, %eax
               	jl	<addr>
               	leaq	<rip>, %rax # <addr>
               	movups	0x4(%rax), %xmm0
               	movups	%xmm0, (%rax)
               	cmpb	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x428, %rsp            # imm = 0x428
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
               	andl	$0xff, %edx
               	movb	%dl, 0x20(%rsp,%rax)
               	leal	0x1(%rax), %edx
               	leal	(%rdx,%rdx,2), %edx
               	andl	$0xff, %edx
               	movb	%dl, 0x21(%rsp,%rax)
               	leal	0x2(%rax), %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	andl	$0xff, %ecx
               	movb	%cl, 0x22(%rsp,%rax)
               	leal	0x3(%rax), %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	andl	$0xff, %ecx
               	movb	%cl, 0x23(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	leaq	0x220(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x200, %edx            # imm = 0x200
               	callq	<addr>
               	xorl	%eax, %eax
               	movzbq	0x220(%rsp,%rax), %rdx
               	leal	(%rax,%rax,2), %ecx
               	andl	$0xff, %ecx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	leaq	0x220(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movq	$0x0, 0x10(%rcx)
               	xorl	%eax, %eax
               	cmpb	$0x0, 0x220(%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x18, %eax
               	jb	<addr>
               	cmpb	$0x48, 0x238(%rsp)
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	xorl	%eax, %eax
               	movq	%rax, 0x18(%rsp)
               	movabsq	$0x123456789abcdef, %rcx # imm = 0x123456789ABCDEF
               	movq	%rcx, 0x8(%rsp)
               	movabsq	$-0x123456789abcdf0, %rcx # imm = 0xFEDCBA9876543210
               	movq	%rcx, 0x10(%rsp)
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	movl	$0x8, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	movl	$0x7, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
