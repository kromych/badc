
avx_halves_and_casts.x64:	file format elf64-x86-64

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

<half>:
               	subq	$0x28, %rsp
               	testl	%edi, %edi
               	je	<addr>
               	leaq	(%rsp), %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	movups	%xmm0, (%rsp)
               	movups	(%rax), %xmm0
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rax
               	vzeroupper
               	movups	%xmm0, 0x10(%rsp)
               	jmp	<addr>

<put>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	testl	%edi, %edi
               	je	<addr>
               	leaq	(%rsp), %rax
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	vmovups	(%rax), %ymm0
               	leave
               	retq
               	leaq	0x20(%rsp), %rax
               	vinserti128	$0x0, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>

<sum>:
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpunpckhqdq	%xmm0, %xmm0, %xmm1 # xmm1 = xmm0[1,1]
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpshufd	$0xb1, %xmm0, %xmm1     # xmm1 = xmm0[1,0,3,2]
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vzeroupper
               	retq

<main>:
               	subq	$0x158, %rsp            # imm = 0x158
               	movabsq	$-0x2dc6bc003d0900, %rax # imm = 0xFFD23943FFC2F700
               	movq	%rax, 0x80(%rsp)
               	movabsq	$-0xf4236001e847a, %rax # imm = 0xFFF0BDC9FFE17B86
               	movq	%rax, 0x88(%rsp)
               	movabsq	$0xf424f0000000c, %rax  # imm = 0xF424F0000000C
               	movq	%rax, 0x90(%rsp)
               	movabsq	$0x2dc6d5001e8492, %rax # imm = 0x2DC6D5001E8492
               	movq	%rax, 0x98(%rsp)
               	movabsq	$-0x700000001, %rax     # imm = 0xFFFFFFF8FFFFFFFF
               	movq	%rax, 0x50(%rsp)
               	movabsq	$-0x150000000f, %rax    # imm = 0xFFFFFFEAFFFFFFF1
               	movq	%rax, 0x58(%rsp)
               	vmovups	0x80(%rsp), %ymm0
               	movups	0x50(%rsp), %xmm14
               	movups	%xmm14, 0x20(%rsp)
               	vmovaps	%ymm0, %ymm14
               	vmovups	%ymm14, 0x30(%rsp)
               	xorl	%edi, %edi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x1, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	vmovups	0x30(%rsp), %ymm0
               	movl	$0x1, %edi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0x80(%rsp), %rax
               	leaq	0x10(%rax), %rsi
               	leaq	0xa0(%rsp), %rdi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x2, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	vmovdqu	0x30(%rsp), %xmm0
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x3, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	vmovups	0x30(%rsp), %ymm0
               	movups	0x20(%rsp), %xmm1
               	xorl	%edi, %edi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0xa0(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	leaq	0x80(%rsp), %rax
               	leaq	0x10(%rax), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x4, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	vmovups	0x30(%rsp), %ymm0
               	movups	0x20(%rsp), %xmm1
               	movl	$0x1, %edi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0xa0(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x5, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	leaq	0x60(%rsp), %rax
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rax)
               	vmovups	0x20(%rsp), %xmm15
               	vmovdqa	%xmm15, %xmm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0xa0(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x6, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	vmovdqu	0x30(%rsp), %xmm0
               	vmovdqa	%xmm0, %xmm0
               	vmovups	0x20(%rsp), %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0xa0(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x7, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	movups	0x20(%rsp), %xmm0
               	vmovdqa	%xmm0, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0xa0(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x8, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	movl	0x80(%rsp), %eax
               	addl	0x84(%rsp), %eax
               	addl	0x88(%rsp), %eax
               	addl	0x8c(%rsp), %eax
               	addl	0x90(%rsp), %eax
               	addl	0x94(%rsp), %eax
               	addl	0x98(%rsp), %eax
               	movl	%eax, %r11d
               	addl	0x9c(%rsp), %r11d
               	movq	%r11, 0x28(%rsp)
               	vmovups	0x30(%rsp), %ymm0
               	callq	<addr>
               	vzeroupper
               	cmpl	0x28(%rsp), %eax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	leaq	0x120(%rsp), %rax
               	movl	$0xbfa00000, 0x120(%rsp) # imm = 0xBFA00000
               	movl	$0xbf400000, 0x124(%rsp) # imm = 0xBF400000
               	movl	$0xbe800000, 0x128(%rsp) # imm = 0xBE800000
               	movl	$0x3e800000, 0x12c(%rsp) # imm = 0x3E800000
               	movl	$0x3f400000, 0x130(%rsp) # imm = 0x3F400000
               	movl	$0x3fa00000, 0x134(%rsp) # imm = 0x3FA00000
               	movl	$0x3fe00000, 0x138(%rsp) # imm = 0x3FE00000
               	movl	$0x40100000, 0x13c(%rsp) # imm = 0x40100000
               	movl	$0x42c80000, 0x70(%rsp) # imm = 0x42C80000
               	movl	$0x42ca0000, 0x74(%rsp) # imm = 0x42CA0000
               	movl	$0x42cc0000, 0x78(%rsp) # imm = 0x42CC0000
               	movl	$0x42ce0000, 0x7c(%rsp) # imm = 0x42CE0000
               	vmovups	0x120(%rsp), %ymm0
               	vextracti128	$0x1, %ymm0, %xmm1
               	movups	%xmm1, 0xc0(%rsp)
               	leaq	0x10(%rax), %rsi
               	vmovups	%ymm0, (%rsp)
               	leaq	0xc0(%rsp), %rdi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	vmovups	(%rsp), %ymm0
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0xa, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	movups	0x70(%rsp), %xmm1
               	vinserti128	$0x0, %xmm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0xc0(%rsp)
               	vmovups	%ymm0, (%rsp)
               	leaq	0xc0(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	vmovups	(%rsp), %ymm0
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0xc0(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	leaq	0x120(%rsp), %rax
               	leaq	0x10(%rax), %rsi
               	vmovups	%ymm0, (%rsp)
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	vmovups	(%rsp), %ymm0
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0xb, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	vmovdqa	%xmm0, %xmm1
               	vmovdqa	%xmm0, %xmm2
               	vaddps	%xmm2, %xmm1, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm3
               	vaddps	%xmm3, %xmm2, %xmm2
               	vmovdqa	%xmm1, %xmm1
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0xc0(%rsp)
               	vmovaps	%xmm1, %xmm3
               	movss	0x120(%rsp), %xmm2
               	addss	%xmm2, %xmm2
               	ucomiss	%xmm2, %xmm3
               	jp	<addr>
               	je	<addr>
               	vzeroupper
               	movl	$0xc, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	vpermilps	$0x1, %xmm1, %xmm3 # xmm3 = xmm1[1,0,0,0]
               	movss	0x124(%rsp), %xmm2
               	addss	%xmm2, %xmm2
               	ucomiss	%xmm2, %xmm3
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x2, %xmm1, %xmm2 # xmm2 = xmm1[2,0,0,0]
               	movss	0x128(%rsp), %xmm1
               	addss	%xmm1, %xmm1
               	ucomiss	%xmm1, %xmm2
               	jp	<addr>
               	jne	<addr>
               	movss	0xcc(%rsp), %xmm2
               	movss	0x12c(%rsp), %xmm1
               	addss	%xmm1, %xmm1
               	ucomiss	%xmm1, %xmm2
               	jp	<addr>
               	jne	<addr>
               	movss	0xd0(%rsp), %xmm2
               	movss	0x130(%rsp), %xmm1
               	addss	%xmm1, %xmm1
               	ucomiss	%xmm1, %xmm2
               	jp	<addr>
               	jne	<addr>
               	movss	0xd4(%rsp), %xmm2
               	movss	0x134(%rsp), %xmm1
               	addss	%xmm1, %xmm1
               	ucomiss	%xmm1, %xmm2
               	jp	<addr>
               	jne	<addr>
               	movss	0xd8(%rsp), %xmm2
               	movss	0x138(%rsp), %xmm1
               	addss	%xmm1, %xmm1
               	ucomiss	%xmm1, %xmm2
               	jp	<addr>
               	jne	<addr>
               	movss	0xdc(%rsp), %xmm2
               	movss	0x13c(%rsp), %xmm1
               	addss	%xmm1, %xmm1
               	ucomiss	%xmm1, %xmm2
               	jp	<addr>
               	jne	<addr>
               	vzeroupper
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rdi
               	leaq	0x120(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm1
               	vextracti128	$0x1, %ymm1, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	vmovapd	%xmm0, %xmm2
               	ucomisd	<rip>, %xmm2
               	jp	<addr>
               	jne	<addr>
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	vzeroupper
               	movl	$0xe, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	vmovdqa	%xmm1, %xmm0
               	vmovdqa	%xmm0, %xmm0
               	vmovups	%ymm0, 0xe0(%rsp)
               	vmovapd	%xmm0, %xmm1
               	ucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilpd	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0]
               	ucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm15
               	vmovapd	%xmm15, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm15
               	ucomisd	%xmm15, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpermilpd	$0x1, %xmm15, %xmm0 # xmm0 = xmm15[1,0]
               	vzeroupper
               	movq	%rax, %xmm15
               	ucomisd	%xmm15, %xmm0
               	jp	<addr>
               	je	<addr>
               	vzeroupper
               	movl	$0xf, %eax
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
