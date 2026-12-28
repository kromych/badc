
int_compare_narrow_width.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rax # <addr>
               	movslq	%eax, %rcx
               	movq	<rip>, %rax # <addr>
               	movslq	%eax, %rax
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rdi # <addr>
               	testl	%ecx, %ecx
               	jl	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	%eax, %ecx
               	jl	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	%ecx, %eax
               	jg	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$0x80000001, %ecx       # imm = 0x80000001
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpl	$0xc, %eax
               	jg	<addr>
               	cmpl	$0xc, %eax
               	jge	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpl	%edi, %edx
               	ja	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpl	%edi, %edx
               	jl	<addr>
               	movl	$0x8, %eax
               	retq
               	cmpl	$0x80000000, %edx       # imm = 0x80000000
               	ja	<addr>
               	movl	$0x9, %eax
               	retq
               	cmpl	%edx, %eax
               	jbe	<addr>
               	movl	$0xb, %eax
               	retq
               	cmpl	$0x80000001, %edx       # imm = 0x80000001
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	cmpq	%r11, %rdx
               	jg	<addr>
               	movl	$0x10, %eax
               	retq
               	movl	%eax, %edx
               	imull	%eax, %edx
               	cmpl	$0x90, %edx
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	movl	%eax, %edx
               	shll	$0x4, %edx
               	cmpl	$0xc0, %edx
               	je	<addr>
               	movl	$0x17, %eax
               	retq
               	movq	%rax, %rdx
               	sarq	$0x2, %rdx
               	cmpl	$0x3, %edx
               	je	<addr>
               	movl	$0x18, %eax
               	retq
               	movl	$0x92492493, %edx       # imm = 0x92492493
               	imulq	%rcx, %rdx
               	sarq	$0x22, %rdx
               	movq	%rdx, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %edx
               	imull	$0x7, %edx, %edx
               	movl	%ecx, %esi
               	subl	%edx, %esi
               	cmpl	$-0x1, %esi
               	je	<addr>
               	movl	$0x1a, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	movsbq	%dl, %rdx
               	movq	<rip>, %rsi # <addr>
               	andl	$0xff, %esi
               	movq	<rip>, %r8 # <addr>
               	movswq	%r8w, %r8
               	testl	%edx, %edx
               	jge	<addr>
               	cmpl	$-0x6e, %edx
               	je	<addr>
               	movl	$0x1d, %eax
               	retq
               	testl	%esi, %esi
               	jle	<addr>
               	cmpl	$0x92, %esi
               	je	<addr>
               	movl	$0x1e, %eax
               	retq
               	cmpl	%r8d, %edx
               	je	<addr>
               	movl	$0x1f, %eax
               	retq
               	movl	$0x10, %edx
               	leaq	<rip>, %r8 # <addr>
               	xorl	%esi, %esi
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %r9       # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %r9       # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %r9       # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movl	$0x3, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	vpmulld	%ymm2, %ymm0, %ymm3
               	leaq	(%r8,%rsi), %r9
               	vmovups	%ymm3, (%r9)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rsi
               	cmpq	$0x40, %rsi
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x14, %edx
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leal	(%rdx,%rdx,2), %r8d
               	movl	%r8d, (%rsi,%rdx,4)
               	incq	%rdx
               	cmpl	$0x14, %edx
               	jl	<addr>
               	leaq	<rip>, %rdx # <addr>
               	cmpl	$0x24, (%rdx,%rax,4)
               	je	<addr>
               	movl	$0x21, %eax
               	retq
               	movslq	%edi, %rsi
               	cmpl	$0x24, (%rdx,%rsi,4)
               	je	<addr>
               	movl	$0x22, %eax
               	retq
               	leal	-0x5(%rax), %esi
               	movslq	%esi, %rsi
               	addl	%ecx, (%rdx,%rsi,4)
               	cmpl	$0x80000016, <rip> # imm = 0x80000016
                                                # <addr>
               	je	<addr>
               	movl	$0x23, %eax
               	retq
               	cmpl	$-0x5, %eax
               	jge	<addr>
               	movl	$0x26, %eax
               	retq
               	cmpl	$0x5, %eax
               	jle	<addr>
               	xorl	%eax, %eax
               	retq
