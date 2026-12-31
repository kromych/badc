
large_struct_copy.x64:	file format elf64-x86-64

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
               	leaq	(%rsp), %rax
               	movabsq	$0xc800000064, %rcx     # imm = 0xC800000064
               	movq	%rcx, (%rsp)
               	movabsq	$0x1900000012c, %rcx    # imm = 0x1900000012C
               	movq	%rcx, 0x8(%rsp)
               	movl	$0xffffffff, 0xb0(%rsp) # imm = 0xFFFFFFFF
               	movl	$0xfffffffe, 0x154(%rsp) # imm = 0xFFFFFFFE
               	movabsq	$0x1f4fffffffd, %rcx    # imm = 0x1F4FFFFFFFD
               	movq	%rcx, 0x1f8(%rsp)
               	movabsq	$0x2bc00000258, %rcx    # imm = 0x2BC00000258
               	movq	%rcx, 0x200(%rsp)
               	movl	$0x320, 0x208(%rsp)     # imm = 0x320
               	leaq	0x10(%rax), %rdx
               	xorl	%eax, %eax
               	vpbroadcastq	<rip>, %ymm0
               	movabsq	$0x300000002, %rcx      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rcx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rcx      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rcx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rcx      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rcx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddd	<rip>, %ymm0, %ymm1
               	leaq	(%rdx,%rax), %rcx
               	vmovups	%ymm1, (%rcx)
               	vpaddd	<rip>, %ymm0, %ymm1
               	vmovups	%ymm1, 0xa4(%rcx)
               	vpaddd	<rip>, %ymm0, %ymm1
               	vmovups	%ymm1, 0x148(%rcx)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	0x210(%rsp), %rdi
               	movl	$0x7e, %esi
               	movl	$0x20c, %edx            # imm = 0x20C
               	callq	<addr>
               	leaq	0x210(%rsp), %rcx
               	leaq	(%rsp), %rax
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	0x20(%rax), %ymm14
               	vmovups	%ymm14, 0x20(%rcx)
               	vmovups	0x40(%rax), %ymm14
               	vmovups	%ymm14, 0x40(%rcx)
               	vmovups	0x60(%rax), %ymm14
               	vmovups	%ymm14, 0x60(%rcx)
               	vmovups	0x80(%rax), %ymm14
               	vmovups	%ymm14, 0x80(%rcx)
               	vmovups	0xa0(%rax), %ymm14
               	vmovups	%ymm14, 0xa0(%rcx)
               	vmovups	0xc0(%rax), %ymm14
               	vmovups	%ymm14, 0xc0(%rcx)
               	vmovups	0xe0(%rax), %ymm14
               	vmovups	%ymm14, 0xe0(%rcx)
               	vmovups	0x100(%rax), %ymm14
               	vmovups	%ymm14, 0x100(%rcx)
               	vmovups	0x120(%rax), %ymm14
               	vmovups	%ymm14, 0x120(%rcx)
               	vmovups	0x140(%rax), %ymm14
               	vmovups	%ymm14, 0x140(%rcx)
               	vmovups	0x160(%rax), %ymm14
               	vmovups	%ymm14, 0x160(%rcx)
               	vmovups	0x180(%rax), %ymm14
               	vmovups	%ymm14, 0x180(%rcx)
               	vmovups	0x1a0(%rax), %ymm14
               	vmovups	%ymm14, 0x1a0(%rcx)
               	vmovups	0x1c0(%rax), %ymm14
               	vmovups	%ymm14, 0x1c0(%rcx)
               	vmovups	0x1e0(%rax), %ymm14
               	vmovups	%ymm14, 0x1e0(%rcx)
               	movq	0x200(%rax), %r10
               	movq	%r10, 0x200(%rcx)
               	movl	0x208(%rax), %r10d
               	movl	%r10d, 0x208(%rcx)
               	vzeroupper
               	cmpl	$0x64, (%rsp)
               	jne	<addr>
               	cmpl	$0xc8, 0x4(%rsp)
               	jne	<addr>
               	cmpl	$0x12c, 0x8(%rsp)       # imm = 0x12C
               	jne	<addr>
               	cmpl	$0x190, 0xc(%rsp)       # imm = 0x190
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	cmpl	$0x1f4, 0x1fc(%rsp)     # imm = 0x1F4
               	jne	<addr>
               	cmpl	$0x258, 0x200(%rsp)     # imm = 0x258
               	jne	<addr>
               	cmpl	$0x2bc, 0x204(%rsp)     # imm = 0x2BC
               	jne	<addr>
               	cmpl	$0x320, 0x208(%rsp)     # imm = 0x320
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	cmpl	$-0x1, 0xb0(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	cmpl	$-0x2, 0x154(%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	cmpl	$-0x3, 0x1f8(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	xorl	%eax, %eax
               	movl	0x220(%rsp,%rax,4), %edx
               	leal	0x3e8(%rax), %esi
               	cmpl	%esi, %edx
               	jne	<addr>
               	movl	0x2c4(%rsp,%rax,4), %edx
               	leal	0x7d0(%rax), %esi
               	cmpl	%esi, %edx
               	jne	<addr>
               	movl	0x368(%rsp,%rax,4), %edx
               	leal	0xbb8(%rax), %esi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	addl	$0x6e, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	addl	$0x3c, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	addl	$0xa, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
